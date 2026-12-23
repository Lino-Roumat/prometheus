//! A pretend phone with the app: the phone's end of the line, for a browser that plays its screen.
//! Usage: phone <what the picture on the PC says>. Prints the address the app would open.

use prometheus_line::{new_secret, Guest, Ticket, Ways};

#[tokio::main]
async fn main() {
    let ticket: Ticket = std::env::args().nth(1).and_then(|t| t.parse().ok()).expect("the ticket");
    let line = Guest::open(&Ways::Nearby, &new_secret(), 0).await.unwrap();
    line.go_to(Some(ticket.place)).await;
    println!("http://127.0.0.1:{}/#pair={}", line.port(), ticket.code);
    // it ends with the test that began it
    let _ = tokio::io::copy(&mut tokio::io::stdin(), &mut tokio::io::sink()).await;
}
