use axum::{
    extract::{Multipart, Path, State},
    response::{Html, Redirect},
    routing::{get, post},
    Form, Router,
};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::{
    fs,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

type Db = Arc<Mutex<Connection>>;

const ADMIN_ACCOUNTS: [(&str, &str); 2] = [
    ("raaghav34@adm.com", "RaagADM@369"),
    ("chitra203.cp@adm.com", "RaagADM@369"),
];

#[derive(Deserialize)]
struct AuthForm {
    username: String,
    password: String,
    role: Option<String>,
}

#[derive(Deserialize)]
struct ReplyForm {
    ticket_id: i64,
    reply_text: String,
}

#[tokio::main]
async fn main() {
    fs::create_dir_all("static/uploads").unwrap();
    let conn = Connection::open("iss_data.db").expect("Failed to open DB");
    init_db(&conn);
    let db = Arc::new(Mutex::new(conn));

    let app = Router::new()
        .route("/", get(home_page))
        .route("/about", get(about_page))
        .route("/guides", get(guides_page))
        .route("/calculator", get(calculator_page))
        .route("/services", get(services_page).post(submit_service))
        .route("/auth", get(auth_page).post(handle_auth))
        .route("/logout", get(handle_logout))
        .route("/profile", get(profile_page).post(update_profile))
        .route("/ask", get(ask_page).post(submit_ticket))
        .route("/inbox", get(inbox_page).post(reply_ticket))
        .route("/community", get(community_page))
        .route("/community/post", post(post_community))
        .route("/dm/:target_user", get(dm_page).post(send_dm))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(db);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("✅ ISS Full Community & Service Portal running on {}", addr);
    axum::serve(listener, app).await.unwrap();
}

fn init_db(conn: &Connection) {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL,
            password TEXT NOT NULL,
            role TEXT NOT NULL,
            avatar TEXT DEFAULT '/static/default_avatar.png'
        );
        CREATE TABLE IF NOT EXISTS tickets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            student_user TEXT NOT NULL,
            ticket_type TEXT NOT NULL,
            category TEXT NOT NULL,
            contact_details TEXT NOT NULL,
            question TEXT NOT NULL,
            image_url TEXT,
            admin_reply TEXT
        );
        CREATE TABLE IF NOT EXISTS community_posts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            crib TEXT NOT NULL,
            author TEXT NOT NULL,
            author_role TEXT NOT NULL,
            author_avatar TEXT NOT NULL,
            message TEXT NOT NULL,
            image_url TEXT,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS parent_dms (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            sender TEXT NOT NULL,
            receiver TEXT NOT NULL,
            message TEXT NOT NULL,
            image_url TEXT,
            created_at TEXT NOT NULL
        );",
    )
    .unwrap();

    for (email, pass) in ADMIN_ACCOUNTS {
        conn.execute(
            "INSERT INTO users (username, password, role) VALUES (?1, ?2, 'admin')
             ON CONFLICT(username) DO UPDATE SET password = excluded.password, role = 'admin'",
            params![email, pass],
        )
        .unwrap();
    }
}

fn is_appropriate(text: &str) -> bool {
    let blocked = [
        "fuck", "shit", "bitch", "asshole", "bastard", "slut", "idiot", "stupid", "scam",
    ];
    let lower = text.to_lowercase();
    !blocked.iter().any(|word| lower.contains(word))
}

fn current_user(jar: &CookieJar, db: &Db) -> Option<(String, String, String)> {
    let uname = jar.get("iss_user")?.value().to_string();
    let conn = db.lock().unwrap();
    conn.query_row(
        "SELECT username, role, avatar FROM users WHERE username = ?1",
        params![uname],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .ok()
}

fn render_template(
    jar: &CookieJar,
    db: &Db,
    file: &str,
    replacements: &[(&str, &str)],
) -> Html<String> {
    let layout = fs::read_to_string("pages/layout.html").unwrap_or_default();
    let mut body = fs::read_to_string(format!("pages/{}", file)).unwrap_or_default();
    for (key, val) in replacements {
        body = body.replace(key, val);
    }

    let user_nav = if let Some((uname, role, avatar)) = current_user(jar, db) {
        let nav_tpl = fs::read_to_string("pages/nav_logged_in.html").unwrap_or_default();
        nav_tpl
            .replace("{{AVATAR}}", &avatar)
            .replace("{{USERNAME}}", &uname)
            .replace("{{ROLE}}", &role)
    } else {
        fs::read_to_string("pages/nav_logged_out.html").unwrap_or_default()
    };

    let final_html = layout
        .replace("{{USER_NAV}}", &user_nav)
        .replace("{{CONTENT}}", &body);
    Html(final_html)
}

async fn home_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    render_template(&jar, &db, "home.html", &[])
}

async fn about_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    render_template(&jar, &db, "about.html", &[])
}

async fn guides_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    render_template(&jar, &db, "guides.html", &[])
}

async fn calculator_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    render_template(&jar, &db, "calculator.html", &[])
}

async fn auth_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    render_template(&jar, &db, "auth.html", &[])
}

async fn handle_auth(
    jar: CookieJar,
    State(db): State<Db>,
    Form(form): Form<AuthForm>,
) -> (CookieJar, Redirect) {
    let uname = form.username.trim().to_lowercase();
    let conn = db.lock().unwrap();

    if let Some(role_choice) = form.role {
        if ADMIN_ACCOUNTS.iter().any(|(email, _)| *email == uname) {
            return (jar, Redirect::to("/auth"));
        }
        let final_role = if role_choice == "parent" {
            "parent"
        } else {
            "student"
        };
        if conn
            .execute(
                "INSERT INTO users (username, password, role) VALUES (?1, ?2, ?3)",
                params![uname, form.password, final_role],
            )
            .is_ok()
        {
            let cookie = Cookie::build(("iss_user", uname)).path("/").build();
            (jar.add(cookie), Redirect::to("/community"))
        } else {
            (jar, Redirect::to("/auth"))
        }
    } else {
        let valid: Result<String, _> = conn.query_row(
            "SELECT username FROM users WHERE username = ?1 AND password = ?2",
            params![uname, form.password],
            |r| r.get(0),
        );
        if valid.is_ok() {
            let cookie = Cookie::build(("iss_user", uname)).path("/").build();
            (jar.add(cookie), Redirect::to("/community"))
        } else {
            (jar, Redirect::to("/auth"))
        }
    }
}

async fn handle_logout(jar: CookieJar) -> (CookieJar, Redirect) {
    let cookie = Cookie::build(("iss_user", "")).path("/").build();
    (jar.remove(cookie), Redirect::to("/"))
}

async fn profile_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    let Some((uname, role, avatar)) = current_user(&jar, &db) else {
        return render_template(&jar, &db, "login_required.html", &[]);
    };
    render_template(
        &jar,
        &db,
        "profile.html",
        &[
            ("{{AVATAR}}", &avatar),
            ("{{USERNAME}}", &uname),
            ("{{ROLE}}", &role),
        ],
    )
}

async fn update_profile(
    jar: CookieJar,
    State(db): State<Db>,
    mut multipart: Multipart,
) -> Redirect {
    let Some((uname, _, _)) = current_user(&jar, &db) else {
        return Redirect::to("/auth");
    };
    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        if field.name() == Some("avatar_file") {
            if let Ok(bytes) = field.bytes().await {
                if !bytes.is_empty() {
                    let filename = format!("avatar_{}_{}.png", uname, chrono::Utc::now().timestamp());
                    let path = format!("static/uploads/{}", filename);
                    if fs::write(&path, &bytes).is_ok() {
                        let url = format!("/{}", path);
                        let conn = db.lock().unwrap();
                        let _ = conn.execute(
                            "UPDATE users SET avatar = ?1 WHERE username = ?2",
                            params![url, uname],
                        );
                    }
                }
            }
        }
    }
    Redirect::to("/profile")
}

async fn services_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    if current_user(&jar, &db).is_none() {
        return render_template(&jar, &db, "login_required.html", &[]);
    }
    render_template(&jar, &db, "services.html", &[])
}

async fn submit_service(
    jar: CookieJar,
    State(db): State<Db>,
    mut multipart: Multipart,
) -> Redirect {
    let Some((uname, _, _)) = current_user(&jar, &db) else {
        return Redirect::to("/auth");
    };

    let mut service_name = String::new();
    let mut phone = String::new();
    let mut whatsapp = String::new();
    let mut email = String::new();
    let mut enrollment = String::new();
    let mut notes = String::new();
    let mut image_url: Option<String> = None;

    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "service_name" => service_name = field.text().await.unwrap_or_default(),
            "phone" => phone = field.text().await.unwrap_or_default(),
            "whatsapp" => whatsapp = field.text().await.unwrap_or_default(),
            "email" => email = field.text().await.unwrap_or_default(),
            "enrollment" => enrollment = field.text().await.unwrap_or_default(),
            "notes" => notes = field.text().await.unwrap_or_default(),
            "payment_proof" => {
                if let Ok(bytes) = field.bytes().await {
                    if !bytes.is_empty() {
                        let fname = format!("pay_{}_{}.png", uname, chrono::Utc::now().timestamp());
                        let path = format!("static/uploads/{}", fname);
                        if fs::write(&path, &bytes).is_ok() {
                            image_url = Some(format!("/{}", path));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let contact_summary = format!(
        "Phone: {} | WhatsApp: {} | Email: {} | Enrollment No: {}",
        phone, whatsapp, email, enrollment
    );
    let conn = db.lock().unwrap();
    let _ = conn.execute(
        "INSERT INTO tickets (student_user, ticket_type, category, contact_details, question, image_url) VALUES (?1, 'PAID_SERVICE', ?2, ?3, ?4, ?5)",
        params![uname, service_name, contact_summary, notes, image_url],
    );
    Redirect::to("/inbox")
}

async fn ask_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    if current_user(&jar, &db).is_none() {
        return render_template(&jar, &db, "login_required.html", &[]);
    }
    render_template(&jar, &db, "ask.html", &[])
}

async fn submit_ticket(
    jar: CookieJar,
    State(db): State<Db>,
    mut multipart: Multipart,
) -> Redirect {
    let Some((uname, _, _)) = current_user(&jar, &db) else {
        return Redirect::to("/auth");
    };

    let mut category = String::from("General");
    let mut question = String::new();
    let mut contact = String::new();
    let mut image_url: Option<String> = None;

    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "category" => category = field.text().await.unwrap_or_default(),
            "contact" => contact = field.text().await.unwrap_or_default(),
            "question" => question = field.text().await.unwrap_or_default(),
            "doubt_image" => {
                if let Ok(bytes) = field.bytes().await {
                    if !bytes.is_empty() {
                        let fname =
                            format!("ticket_{}_{}.png", uname, chrono::Utc::now().timestamp());
                        let path = format!("static/uploads/{}", fname);
                        if fs::write(&path, &bytes).is_ok() {
                            image_url = Some(format!("/{}", path));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if !question.trim().is_empty() && is_appropriate(&question) {
        let conn = db.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO tickets (student_user, ticket_type, category, contact_details, question, image_url) VALUES (?1, 'ENQUIRY', ?2, ?3, ?4, ?5)",
            params![uname, category, contact, question, image_url],
        );
    }
    Redirect::to("/inbox")
}

async fn inbox_page(jar: CookieJar, State(db): State<Db>) -> Html<String> {
    let Some((uname, role, _)) = current_user(&jar, &db) else {
        return render_template(&jar, &db, "login_required.html", &[]);
    };

    let item_tpl = fs::read_to_string("pages/inbox_item.html").unwrap_or_default();
    let reply_form_tpl = fs::read_to_string("pages/inbox_reply_form.html").unwrap_or_default();
    let mut items_html = String::new();

    {
        let conn = db.lock().unwrap();
        let query = if role == "admin" {
            "SELECT id, student_user, ticket_type, category, contact_details, question, image_url, admin_reply FROM tickets ORDER BY id DESC"
        } else {
            "SELECT id, student_user, ticket_type, category, contact_details, question, image_url, admin_reply FROM tickets WHERE student_user = ?1 ORDER BY id DESC"
        };
        let mut stmt = conn.prepare(query).unwrap();
        let rows = if role == "admin" {
            stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            })
            .unwrap()
        } else {
            stmt.query_map(params![uname], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            })
            .unwrap()
        };

        for row in rows.flatten() {
            let (id, sender, t_type, cat, contact, q, img, reply) = row;
            let badge = if t_type == "PAID_SERVICE" {
                "💳 PAID SERVICE ORDER"
            } else {
                "📩 GENERAL ENQUIRY"
            };
            let img_block = img
                .map(|u| {
                    format!(
                        r#"<br><img src="{}" style="max-width:300px; border-radius:8px; margin-top:8px;">"#,
                        u
                    )
                })
                .unwrap_or_default();
            let reply_section = if let Some(rep) = reply {
                format!(
                    r#"<div class="admin-reply"><strong>ISS Private Reply:</strong> {}</div>"#,
                    rep
                )
            } else if role == "admin" {
                reply_form_tpl
                    .replace("{{TICKET_ID}}", &id.to_string())
                    .replace("{{SENDER}}", &sender)
            } else {
                "<p>⏳ Private message sent to ISS Admin. Waiting for reply...</p>".to_string()
            };
            let card = item_tpl
                .replace("{{BADGE}}", badge)
                .replace("{{SENDER}}", &sender)
                .replace("{{CATEGORY}}", &cat)
                .replace("
