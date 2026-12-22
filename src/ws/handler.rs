//! WebSocket connection handler

use axum::{
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, Extension, Query},
    http::StatusCode,
    response::IntoResponse,
};
use sea_orm::DatabaseConnection;
use serde::Deserialize;
use uuid::Uuid;

use super::hub::WsHub;
use crate::api::access::{project_by_id_for_user, Need};
use crate::auth::jwt::{validate_token, JwtConfig};

#[derive(Deserialize)]
pub struct WsParams {
    pub token: String,
    pub project_id: String,
}

/// GET /ws?token=xxx&project_id=xxx
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Extension(hub): Extension<WsHub>,
    Extension(db): Extension<DatabaseConnection>,
    Query(params): Query<WsParams>,
) -> impl IntoResponse {
    let (user_id, user_name, project_id) = match authorize(&db, &params).await {
        Ok(access) => access,
        Err(status) => return status.into_response(),
    };

    ws.on_upgrade(move |socket| handle_socket(socket, hub, project_id, user_id, user_name))
        .into_response()
}

/// Vérifie le jeton et l'accès au projet : (utilisateur, nom affiché, projet)
pub async fn authorize(db: &DatabaseConnection, params: &WsParams) -> Result<(Uuid, String, Uuid), StatusCode> {
    let claims = validate_token(&params.token, &JwtConfig::default()).map_err(|_| StatusCode::UNAUTHORIZED)?;
    if claims.token_type != "access" {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;
    let project_id = Uuid::parse_str(&params.project_id).map_err(|_| StatusCode::BAD_REQUEST)?;

    project_by_id_for_user(db, user_id, project_id, Need::Read)
        .await
        .map_err(|(status, _)| status)?;

    Ok((user_id, claims.email, project_id))
}

async fn handle_socket(
    mut socket: WebSocket,
    hub: WsHub,
    project_id: Uuid,
    user_id: Uuid,
    user_name: String,
) {
    // Subscribe to project channel
    let mut rx = hub.subscribe(project_id).await;

    // Register presence
    hub.join(project_id, user_id, user_name).await;

    // Send current presence to new connection
    let presence = hub.get_presence(project_id).await;
    let presence_msg = serde_json::json!({
        "event": "presence",
        "project_id": project_id.to_string(),
        "data": { "users": presence }
    });
    let _ = socket.send(Message::Text(serde_json::to_string(&presence_msg).unwrap().into())).await;

    // Forward broadcast messages to this socket
    loop {
        tokio::select! {
            // Receive from broadcast channel → send to client
            Ok(msg) = rx.recv() => {
                let json = serde_json::to_string(&msg).unwrap();
                if socket.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
            // Receive from client (ping/pong, or future: client events)
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(data))) => {
                        let _ = socket.send(Message::Pong(data)).await;
                    }
                    _ => {}
                }
            }
        }
    }

    // Cleanup
    hub.leave(project_id, user_id).await;
}
