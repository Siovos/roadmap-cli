use axum::{
    extract::Request,
    http::{header, uri::Authority, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Router,
};
use std::net::{IpAddr, SocketAddr};
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;

use super::assets::serve_static;
use super::routes::{api_get_phase, api_list_phases, api_report, api_update_phase_status, index, phase_detail, phases_list};
use crate::auth;

/// Pages et API locales, sans authentification.
///
/// Pas de CORS ici : la page Kanban est servie par la même origine. L'autoriser
/// laisserait n'importe quel site ouvert dans le navigateur lire et modifier
/// la roadmap tant que le serveur tourne.
fn local_routes() -> Router {
    Router::new()
        // HTML routes
        .route("/", get(index))
        .route("/phases", get(phases_list))
        .route("/phases/{id}", get(phase_detail))
        // API routes
        .route("/api/phases", get(api_list_phases))
        .route("/api/phases/{id}", get(api_get_phase))
        .route("/api/phases/{id}/status", post(api_update_phase_status))
        .route("/api/report", get(api_report))
        // Static assets
        .route("/static/{*path}", get(serve_static))
        .layer(middleware::from_fn(require_local_host))
}

/// Refuse les requêtes adressées à un nom de domaine.
///
/// Sans CORS, un site peut encore faire pointer son propre domaine vers cette
/// machine (« DNS rebinding ») : le navigateur croit alors rester sur la même
/// origine. L'en-tête Host garde ce nom de domaine, ce qui permet de le bloquer.
async fn require_local_host(request: Request, next: Next) -> Response {
    let host = request.headers().get(header::HOST).map(|h| h.to_str().unwrap_or(""));
    match host {
        Some(host) if !is_local_host(host) => (
            StatusCode::MISDIRECTED_REQUEST,
            "Accès refusé : utilisez localhost ou l'adresse IP de cette machine.",
        )
            .into_response(),
        // Un navigateur envoie toujours Host
        _ => next.run(request).await,
    }
}

/// Vrai pour localhost et les adresses IP, qu'un site tiers ne peut pas usurper
fn is_local_host(host: &str) -> bool {
    let Ok(authority) = host.parse::<Authority>() else {
        return false;
    };
    let name = authority.host().trim_end_matches('.').to_ascii_lowercase();
    let ip = name.trim_start_matches('[').trim_end_matches(']');
    name == "localhost" || name.ends_with(".localhost") || ip.parse::<IpAddr>().is_ok()
}

/// Connexion à la base du mode SaaS. En cas d'échec, explique pourquoi et
/// renvoie `None` : le serveur garde alors le seul mode local.
async fn connect_saas(url: &str) -> Option<sea_orm::DatabaseConnection> {
    // Sans secret solide, n'importe qui pourrait forger un jeton :
    // on n'ouvre pas les routes authentifiées.
    if let Err(e) = auth::jwt::secret_from_env() {
        eprintln!("Mode SaaS désactivé : {}", e);
        return None;
    }
    match crate::db::create_pool(url).await {
        Ok(pool) => Some(pool),
        Err(e) => {
            eprintln!("Mode SaaS désactivé : base de données injoignable ({})", e);
            None
        }
    }
}

/// CORS des routes SaaS : seul le frontend configuré peut les appeler
fn saas_cors(frontend_url: &str) -> CorsLayer {
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    match frontend_url.parse::<HeaderValue>() {
        Ok(origin) if frontend_url != "*" => cors.allow_origin(origin),
        _ => {
            eprintln!("FRONTEND_URL invalide : aucun frontend n'est autorisé");
            cors
        }
    }
}

/// Run the web server
pub async fn run_server(host: IpAddr, port: u16, open_browser: bool) {
    // Try to connect to DB for SaaS mode
    dotenvy::dotenv().ok();
    let pool = match std::env::var("DATABASE_URL") {
        Ok(url) if !url.is_empty() => connect_saas(&url).await,
        _ => None,
    };

    // Ni base ni roadmap locale : rien à servir. Mieux vaut échouer clairement
    // (et laisser Docker relancer) que tourner sans l'API demandée.
    if pool.is_none() && !std::path::Path::new(".phases").exists() {
        eprintln!("Aucune roadmap dans ce dossier (roadmap init) et pas de base disponible : arrêt.");
        std::process::exit(1);
    }

    let mut app = local_routes();

    // Add auth + API v1 + WebSocket routes if DB is available
    if let Some(pool) = pool {
        let ws_hub = crate::ws::hub::WsHub::new();
        let device_store = auth::device::DeviceStore::new();

        let saas = Router::new()
            .route("/api/auth/register", post(auth::routes::register))
            .route("/api/auth/login", post(auth::routes::login))
            .route("/api/auth/refresh", post(auth::routes::refresh))
            // Device flow (CLI login)
            .route("/api/auth/device", post(auth::device::request_device_code))
            .route("/api/auth/device/approve", post(auth::device::approve_device))
            .route("/api/auth/device/deny", post(auth::device::deny_device))
            .route("/api/auth/device/{device_code}", get(auth::device::poll_device))
            .nest("/api/v1", crate::api::router::api_v1_router())
            .route("/ws", get(crate::ws::handler::ws_handler))
            .layer(Extension(pool))
            .layer(Extension(ws_hub))
            .layer(Extension(device_store))
            .layer(saas_cors(&auth::device::frontend_url()));

        app = app.merge(saas);
    }

    let addr = SocketAddr::from((host, port));
    // 0.0.0.0 et :: ne sont pas des adresses à ouvrir dans un navigateur
    let url = if host.is_loopback() || host.is_unspecified() {
        format!("http://localhost:{}", port)
    } else {
        format!("http://{}", addr)
    };

    println!("Serveur web démarré sur {}", url);
    println!();
    println!("  Kanban:  {}/", url);
    println!("  Phases:  {}/phases", url);
    println!("  API:     {}/api/phases", url);
    println!();
    if !host.is_loopback() {
        eprintln!("Attention : écoute sur {}. Les pages et l'API locales n'ont pas d'authentification.", addr);
        eprintln!();
    }
    println!("Appuyez sur Ctrl+C pour arrêter");

    if open_browser {
        if let Err(e) = open::that(&url) {
            eprintln!("Impossible d'ouvrir le navigateur: {}", e);
        }
    }

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    async fn preflight(app: Router, path: &str, origin: &str) -> Response {
        let request = Request::options(path)
            .header(header::ORIGIN, origin)
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
            .body(Body::empty())
            .unwrap();
        app.oneshot(request).await.unwrap()
    }

    fn allowed_origin(response: &Response) -> Option<&str> {
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|v| v.to_str().unwrap())
    }

    #[tokio::test]
    async fn api_locale_fermee_aux_autres_sites() {
        let response = preflight(local_routes(), "/api/phases/1/status", "https://exemple.test").await;
        assert_eq!(allowed_origin(&response), None);

        let request = Request::get("/api/report")
            .header(header::ORIGIN, "https://exemple.test")
            .body(Body::empty())
            .unwrap();
        let response = local_routes().oneshot(request).await.unwrap();
        assert_eq!(allowed_origin(&response), None);
    }

    #[tokio::test]
    async fn routes_saas_ouvertes_au_seul_frontend() {
        let front = "https://app.exemple.test";
        let app = || Router::new().route("/x", post(|| async {})).layer(saas_cors(front));

        assert_eq!(allowed_origin(&preflight(app(), "/x", front).await), Some(front));
        // Le navigateur compare cette valeur à l'origine du site et bloque si elle diffère
        let other = preflight(app(), "/x", "https://autre.test").await;
        assert_ne!(allowed_origin(&other), Some("https://autre.test"));
        assert_ne!(allowed_origin(&other), Some("*"));
    }

    #[tokio::test]
    async fn joker_refuse_comme_frontend() {
        let app = Router::new().route("/x", post(|| async {})).layer(saas_cors("*"));
        assert_eq!(allowed_origin(&preflight(app, "/x", "https://autre.test").await), None);
    }

    #[test]
    fn hotes_locaux_reconnus() {
        for host in ["localhost", "localhost:7878", "LOCALHOST:7878", "app.localhost", "127.0.0.1:7878", "[::1]:7878", "192.168.1.20:7878"] {
            assert!(is_local_host(host), "{host}");
        }
        for host in ["", "exemple.test", "exemple.test:7878", "localhost.exemple.test", "127.0.0.1.exemple.test", "xlocalhost"] {
            assert!(!is_local_host(host), "{host}");
        }
    }

    #[tokio::test]
    async fn api_locale_refuse_un_domaine_tiers() {
        let status = |host: &'static str| async move {
            let request = Request::post("/api/phases/1/status")
                .header(header::HOST, host)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap();
            local_routes().oneshot(request).await.unwrap().status()
        };
        assert_eq!(status("exemple.test:7878").await, StatusCode::MISDIRECTED_REQUEST);
        assert_ne!(status("localhost:7878").await, StatusCode::MISDIRECTED_REQUEST);
    }
}
