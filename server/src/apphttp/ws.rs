use axum::extract::ws::Message as AxumMessage;
use axum::{
    extract::{
        State,
        ws::{WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use common::{ClientMessage, warning_println};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::connection::Connection;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(conn): State<Arc<Connection>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, conn))
}
// it should be added that the json request ids get stored so if the get send twice they dont get executed twice

async fn handle_socket(mut socket: WebSocket, conn: Arc<Connection>) {
    common::debug_println!("WebSocket connected");

    while let Some(Ok(AxumMessage::Text(text))) = socket.recv().await {
        match serde_json::from_str::<ClientMessage>(&text) {
            Ok(client_msg) => {
                // print the whole message
                common::debug_println!("Received request: {:#?}", client_msg);

                // match on the variants to handle specific logic
                match client_msg {
                    ClientMessage::CreateUser(data) => {
                        common::debug_println!("Creating user: {}", data.username);
                    }
                    ClientMessage::CreateChat(data) => {
                        common::debug_println!("Creating chat: {}", data.chatname);
                        match conn.create_chat(&data).await {
                            Ok(_) => {
                                common::debug_println!("Chat created successfully");
                            }
                            Err(e) => {
                                warning_println!("Failed to create chat: {}", e);
                            }
                        }
                    }
                    ClientMessage::CreateMessage(data) => {
                        common::debug_println!("Message from {} to {}", data.username, data.to);
                        if let Err(e) = conn.create_message(&data).await {
                            warning_println!("Failed to create message: {}", e);
                        }
                    }
                    ClientMessage::GetContacts(data) => {
                        common::debug_println!("Getting contacts for: {}", data.userid);

                        match conn.get_contacts(data.userid).await {
                            Ok(users) => {
                                let contacts: Vec<(i64, String)> = users
                                    .into_iter()
                                    .map(|user| (user.uid, user.user_name))
                                    .collect();

                                let response = serde_json::json!({
                                    "type": "Contacts",
                                    "data": contacts
                                });

                                let json = response.to_string();

                                common::debug_println!("Sending JSON: {}", json);

                                if let Err(e) = socket.send(AxumMessage::Text(json.into())).await {
                                    warning_println!("Failed to send contacts: {}", e);
                                    break;
                                }
                            }

                            Err(e) => {
                                warning_println!("Failed to get contacts: {}", e);
                            }
                        }
                    }
                    ClientMessage::GetMessages(data) => {
                        common::debug_println!("Getting messages for: {} and {}", data.userid, data.partnerid);
                        
                        let cid: i64 = match conn.get_cid(data.userid, data.partnerid).await {
                            Ok(id) => id,
                            Err(err) => {
                                common::debug_println!("failed to get cid: {:?}", err);
                                0 // fallback i64
                            }
                        };

                        common::debug_println!("cid: {:?}", &cid);

                        match conn.read_messages_from_chat(cid, 2500).await { // loading 2500 messages for now change later !!!!!
                            Ok(messages) => {
                                common::debug_println!("loaded {} messages", messages.len());
                                

                                let response = serde_json::json!({
                                    "type": "Messages",
                                    "data": messages
                                });

                                let json = response.to_string();

                                common::debug_println!("Sending JSON: {}", json);

                                if let Err(e) = socket.send(AxumMessage::Text(json.into())).await {
                                    warning_println!("Failed to send contacts: {}", e);
                                    break;
                                }

                            }
                            Err(sqlx::Error::RowNotFound) => {
                                common::debug_println!("no messages found for cid {}", cid);
                            }
                            Err(err) => {
                                common::debug_println!("failed to read messages for cid {}: {:?}", cid, err);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                println!("Error deserializing: {}\n. Raw text: {}", e, text);
            }
        }
    }

    common::debug_println!("WebSocket disconnected");
}
