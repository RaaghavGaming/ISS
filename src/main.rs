use axum::{
    extract::Form,
    response::Html,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::fs;

#[derive(Deserialize)]
struct HelpTicket {
    student_name: String,
    stream: String,
    category: String,
    question: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(home_page))
        .route("/guides", get(guides_page))
        .route("/calculator", get(calculator_page))
        .route("/ask", get(ask_page).post(handle_ticket));

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap();

    println!("✅ Upgraded NIOS Help Desk running on {}", addr);
    axum::serve(listener, app).await.unwrap();
}

fn load_page(file_name: &str) -> Html<String> {
    let layout = fs::read_to_string("pages/layout.html").unwrap_or_default();
    let body = fs::read_to_string(format!("pages/{}", file_name)).unwrap_or_default();
    Html(layout.replace("{{CONTENT}}", &body))
}

async fn home_page() -> Html<String> {
    load_page("home.html")
}

async fn guides_page() -> Html<String> {
    load_page("guides.html")
}

async fn calculator_page() -> Html<String> {
    load_page("calculator.html")
}

async fn ask_page() -> Html<String> {
    load_page("ask.html")
}

async fn handle_ticket(Form(ticket): Form<HelpTicket>) -> Html<String> {
    println!("\n📩 NEW QUERY [{}]:", ticket.category);
    println!("From: {} ({})", ticket.student_name, ticket.stream);
    println!("Question: {}\n", ticket.question);

    let layout = fs::read_to_string("pages/layout.html").unwrap_or_default();
    let msg = format!(
        "<div class='card' style='text-align:center'><h2>✅ Ticket Received!</h2><p>Thank you, <b>{}</b> ({}) for asking about <b>{}</b>.</p><p><i>\"{}\"</i></p><a href='/' class='btn'>Return Home</a></div>",
        ticket.student_name, ticket.stream, ticket.category, ticket.question
    );
    Html(layout.replace("{{CONTENT}}", &msg))
}
