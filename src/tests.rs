#![allow(clippy::panic_in_result_fn)] // assertions are the point of tests

use cot::auth::db::DatabaseUser;
use cot::db::{Auto, Database, Model, query};
use cot::http::HeaderValue;
use cot::http::header::AUTHORIZATION;
use cot::request::Request;
use cot::response::Response;
use cot::router::Router;
use cot::test::{TestDatabase, TestRequestBuilder};
use cot::{App as _, Body, Method, StatusCode};
use serde_json::{Value, json};

use crate::migrations;
use crate::models::{
    ApiToken, Emergency, MONEY_REASON_ENTREGA, MoneyMovement, REASON_AJUSTE, REASON_ENTREGA,
    ROLE_USER, Role, StockItem, StockMovement, UserProfile,
};
use crate::{AdminSeed, InnovaBackApp, seed_admin};

fn test_error(message: impl Into<String>) -> cot::Error {
    cot::Error::internal(std::io::Error::other(message.into()))
}

fn admin_seed() -> AdminSeed {
    AdminSeed {
        username: "admin".to_owned(),
        password: "admin1234".to_owned(),
        display_name: "Administrador".to_owned(),
    }
}

async fn test_database(with_auth: bool) -> cot::Result<TestDatabase> {
    let mut database = TestDatabase::new_sqlite().await?;
    if with_auth {
        database.with_auth();
    }
    database
        .add_migrations(migrations::MIGRATIONS.to_vec())
        .run_migrations()
        .await;
    Ok(database)
}

async fn setup() -> cot::Result<(TestDatabase, Router)> {
    let database = test_database(true).await?;
    seed_admin(&database.database(), &admin_seed()).await?;
    Ok((database, InnovaBackApp.router()))
}

fn get(router: &Router, db: &Database, url: &str) -> Request {
    TestRequestBuilder::get(url)
        .router(router.clone())
        .database(db.clone())
        .build()
}

fn post(router: &Router, db: &Database, url: &str) -> Request {
    TestRequestBuilder::post(url)
        .router(router.clone())
        .database(db.clone())
        .build()
}

fn json_request(
    router: &Router,
    db: &Database,
    method: Method,
    url: &str,
    body: &Value,
) -> Request {
    TestRequestBuilder::with_method(url, method)
        .router(router.clone())
        .database(db.clone())
        .json(body)
        .build()
}

fn with_token(mut request: Request, token: &str) -> cot::Result<Request> {
    let value = HeaderValue::from_str(&format!("Bearer {token}")).map_err(cot::Error::wrap)?;
    request.headers_mut().insert(AUTHORIZATION, value);
    Ok(request)
}

async fn json_body(response: Response) -> cot::Result<Value> {
    let bytes = response.into_body().into_bytes().await?;
    serde_json::from_slice(&bytes).map_err(|error| test_error(error.to_string()))
}

fn string_field<'a>(value: &'a Value, key: &str) -> cot::Result<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| test_error(format!("missing string field `{key}`")))
}

fn integer_field(value: &Value, key: &str) -> cot::Result<i64> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| test_error(format!("missing integer field `{key}`")))
}

fn float_field(value: &Value, key: &str) -> cot::Result<f64> {
    value
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| test_error(format!("missing float field `{key}`")))
}

fn first_element(values: &[Value]) -> cot::Result<&Value> {
    values.first().ok_or_else(|| test_error("missing first element"))
}

fn array_field<'a>(value: &'a Value, key: &str) -> cot::Result<&'a Vec<Value>> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| test_error(format!("missing array field `{key}`")))
}

fn find_row<'a>(rows: &'a [Value], key: &str, expected: &str) -> Option<&'a Value> {
    rows.iter()
        .find(|row| row.get(key).and_then(Value::as_str) == Some(expected))
}

fn sum_integer_field(rows: &[Value], field: &str) -> i64 {
    rows.iter()
        .filter_map(|row| row.get(field).and_then(Value::as_i64))
        .fold(0, i64::saturating_add)
}

fn user_id(value: &Value) -> cot::Result<i64> {
    let user = value
        .get("user")
        .ok_or_else(|| test_error("missing user object"))?;
    integer_field(user, "id")
}

async fn login(
    router: &Router,
    db: &Database,
    username: &str,
    password: &str,
) -> cot::Result<Value> {
    let body = json!({ "username": username, "password": password });
    let response = router
        .handle(json_request(
            router,
            db,
            Method::POST,
            "/api/auth/login",
            &body,
        ))
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

#[cot::test]
async fn user_profile_round_trip() -> cot::Result<()> {
    let database = test_database(false).await?;
    let db = database.database();

    let mut profile = UserProfile {
        id: Auto::auto(),
        user_id: 42,
        role: "admin".to_owned(),
        display_name: "Persona de Prueba".to_owned(),
        active: true,
        created_at: chrono::Utc::now().naive_utc(),
    };
    profile.save(&db).await?;

    let loaded = query!(UserProfile, $user_id == 42).get(&db).await?;
    let Some(loaded) = loaded else {
        return Err(test_error("profile was not persisted"));
    };
    assert_eq!(loaded.display_name, "Persona de Prueba");
    assert_eq!(loaded.role(), Role::Admin);
    assert!(loaded.is_admin());
    assert!(loaded.active);

    Ok(())
}

#[cot::test]
async fn duplicate_token_hash_is_rejected() -> cot::Result<()> {
    let database = test_database(false).await?;
    let db = database.database();

    let mut token = ApiToken {
        id: Auto::auto(),
        user_id: 42,
        token_hash: "duplicated-hash".to_owned(),
        created_at: chrono::Utc::now().naive_utc(),
    };
    token.save(&db).await?;

    let mut duplicate = ApiToken {
        id: Auto::auto(),
        user_id: 43,
        token_hash: "duplicated-hash".to_owned(),
        created_at: chrono::Utc::now().naive_utc(),
    };
    assert!(duplicate.save(&db).await.is_err());

    Ok(())
}

#[cot::test]
async fn money_movement_round_trip() -> cot::Result<()> {
    let database = test_database(false).await?;
    let db = database.database();

    let mut movement = MoneyMovement {
        id: Auto::auto(),
        emergency_code: "TMO-TEST-0001".to_owned(),
        amount_clp: 180_000,
        reason: MONEY_REASON_ENTREGA.to_owned(),
        note: Some("Prueba".to_owned()),
        created_by: 1,
        created_at: chrono::Utc::now().naive_utc(),
    };
    movement.save(&db).await?;

    let loaded = MoneyMovement::objects().all(&db).await?;
    assert_eq!(loaded.len(), 1);
    let Some(loaded) = loaded.first() else {
        return Err(test_error("money movement was not persisted"));
    };
    assert_eq!(loaded.emergency_code, "TMO-TEST-0001");
    assert_eq!(loaded.amount_clp, 180_000);
    assert_eq!(loaded.reason, MONEY_REASON_ENTREGA);

    Ok(())
}

#[cot::test]
async fn seed_admin_is_idempotent_and_preserves_role() -> cot::Result<()> {
    let database = test_database(true).await?;
    let db = database.database();
    let seed = admin_seed();

    seed_admin(&db, &seed).await?;
    seed_admin(&db, &seed).await?;

    let users = DatabaseUser::objects().all(&db).await?;
    assert_eq!(users.len(), 1);
    let profiles = UserProfile::objects().all(&db).await?;
    assert_eq!(profiles.len(), 1);

    let Some(mut profile) = profiles.into_iter().next() else {
        return Err(test_error("profile was not created"));
    };
    profile.role = ROLE_USER.to_owned();
    profile.save(&db).await?;

    seed_admin(&db, &seed).await?;
    let reloaded = query!(UserProfile, $user_id == profile.user_id)
        .get(&db)
        .await?;
    let Some(reloaded) = reloaded else {
        return Err(test_error("profile disappeared"));
    };
    assert_eq!(reloaded.role(), Role::User);

    Ok(())
}

#[cot::test]
async fn seed_demo_is_gated_and_idempotent() -> cot::Result<()> {
    // SAFETY: no other test reads or writes this variable.
    unsafe {
        std::env::remove_var("INNOVA_SEED_DEMO");
    }
    let database = test_database(true).await?;
    let db = database.database();
    seed_admin(&db, &admin_seed()).await?;

    crate::seed::seed_demo(&db).await?;
    assert!(crate::models::Emergency::objects().all(&db).await?.is_empty());

    // SAFETY: no other test reads or writes this variable.
    unsafe {
        std::env::set_var("INNOVA_SEED_DEMO", "1");
    }
    crate::seed::seed_demo(&db).await?;
    crate::seed::seed_demo(&db).await?;

    assert_eq!(StockItem::objects().all(&db).await?.len(), 5);
    assert_eq!(Emergency::objects().all(&db).await?.len(), 27);
    assert_eq!(StockMovement::objects().all(&db).await?.len(), 22);
    let money_movements = MoneyMovement::objects().all(&db).await?;
    assert_eq!(money_movements.len(), 3);
    assert!(money_movements.iter().any(|movement| {
        movement.emergency_code == "TMO-DEM0-MN23" && movement.amount_clp == 180_000
    }));

    // Every help type is represented by at least one demo emergency.
    let records = Emergency::objects().all(&db).await?;

    {
        use chrono::{Datelike, TimeZone};
        use chrono_tz::America::Santiago;

        let mut months = std::collections::HashSet::new();
        let mut weekdays = std::collections::HashSet::new();
        for record in &records {
            let local = Santiago.from_utc_datetime(&record.created_at);
            months.insert(local.format("%Y-%m").to_string());
            weekdays.insert(local.weekday().num_days_from_monday());
        }
        assert!(
            months.len() >= 2,
            "expected demo requests in at least two months"
        );
        assert!(weekdays.len() > 1, "expected demo requests on several weekdays");
    }
    let help_types: std::collections::HashSet<&str> =
        records.iter().map(|record| record.help_type.as_str()).collect();
    for expected in ["alimentos", "higiene", "abrigo", "dinero", "materiales", "otro"] {
        assert!(
            help_types.contains(expected),
            "demo data is missing help type {expected}"
        );
    }

    // Every one of the 10 official macrosectors has at least one case.
    let sectors: std::collections::HashSet<&str> = records
        .iter()
        .filter_map(|record| record.macrosector.as_deref())
        .collect();
    assert_eq!(sectors.len(), 10, "expected all 10 macrosectors covered");
    assert!(
        records.iter().any(|record| record.macrosector.is_none()),
        "expected at least one off-map case"
    );

    let code = "TMO-DEM0-AB12".to_owned();
    let Some(record) = query!(Emergency, $code == code).get(&db).await? else {
        return Err(test_error("demo emergency was not created"));
    };
    assert_eq!(record.macrosector.as_deref(), Some("centro"));
    assert_eq!(record.state(), crate::models::EmergencyState::Entregada);

    // Money records never consume stock.
    let money_code = "TMO-DEM0-MN23".to_owned();
    let Some(money) = query!(Emergency, $code == money_code).get(&db).await? else {
        return Err(test_error("money demo emergency was not created"));
    };
    assert_eq!(money.macrosector.as_deref(), Some("pueblo-nuevo"));
    assert_eq!(money.delivered, "[]");

    // SAFETY: restore the environment for other tests.
    unsafe {
        std::env::remove_var("INNOVA_SEED_DEMO");
    }
    Ok(())
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn full_auth_and_admin_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let registration = json!({
        "username": "jperez",
        "display_name": "Juan Pérez",
        "password": "clave-segura-123",
    });
    let response = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    let registered = json_body(response).await?;
    let user_token = string_field(&registered, "token")?.to_owned();
    let user = user_id(&registered)?;

    let duplicate = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);

    let invalid = json!({
        "username": "x",
        "display_name": "J",
        "password": "short",
    });
    let invalid_response = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &invalid,
        ))
        .await?;
    assert_eq!(invalid_response.status(), StatusCode::BAD_REQUEST);

    let response = router
        .handle(with_token(get(&router, &db, "/api/me"), &user_token)?)
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let me = json_body(response).await?;
    assert_eq!(string_field(&me, "role")?, "user");

    let anonymous = router.handle(get(&router, &db, "/api/admin/users")).await?;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    let user_listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/users"),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_listing.status(), StatusCode::FORBIDDEN);

    let user_stats = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stats"),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_stats.status(), StatusCode::FORBIDDEN);

    let invalid_credentials = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/login",
            &json!({ "username": "jperez", "password": "clave-incorrecta" }),
        ))
        .await?;
    assert_eq!(invalid_credentials.status(), StatusCode::UNAUTHORIZED);

    let admin_login = login(&router, &db, "admin", "admin1234").await?;
    let admin_token = string_field(&admin_login, "token")?.to_owned();
    let admin = user_id(&admin_login)?;

    let listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/users"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(listing.status(), StatusCode::OK);
    let listing = json_body(listing).await?;
    let users = listing
        .get("users")
        .and_then(Value::as_array)
        .ok_or_else(|| test_error("missing users array"))?;
    assert_eq!(users.len(), 2);

    let stats = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stats"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(stats.status(), StatusCode::OK);
    let stats = json_body(stats).await?;
    assert_eq!(integer_field(&stats, "total")?, 2);
    assert_eq!(integer_field(&stats, "admins")?, 1);

    let role_url = format!("/api/admin/users/{user}/role");
    let promote = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &role_url,
                &json!({ "role": "admin" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(promote.status(), StatusCode::OK);

    let promoted_listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/users"),
            &user_token,
        )?)
        .await?;
    assert_eq!(promoted_listing.status(), StatusCode::OK);

    let demote = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &role_url,
                &json!({ "role": "user" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(demote.status(), StatusCode::OK);

    let demoted_listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/users"),
            &user_token,
        )?)
        .await?;
    assert_eq!(demoted_listing.status(), StatusCode::FORBIDDEN);

    let invalid_role = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &role_url,
                &json!({ "role": "superuser" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(invalid_role.status(), StatusCode::BAD_REQUEST);

    let missing_role = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                "/api/admin/users/999999/role",
                &json!({ "role": "admin" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(missing_role.status(), StatusCode::NOT_FOUND);

    let self_role_url = format!("/api/admin/users/{admin}/role");
    let self_role = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &self_role_url,
                &json!({ "role": "user" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(self_role.status(), StatusCode::BAD_REQUEST);

    let status_url = format!("/api/admin/users/{user}/status");
    let deactivate = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &status_url,
                &json!({ "active": false }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(deactivate.status(), StatusCode::OK);

    let revoked = router
        .handle(with_token(get(&router, &db, "/api/me"), &user_token)?)
        .await?;
    assert_eq!(revoked.status(), StatusCode::UNAUTHORIZED);

    let inactive_login = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/login",
            &json!({ "username": "jperez", "password": "clave-segura-123" }),
        ))
        .await?;
    assert_eq!(inactive_login.status(), StatusCode::FORBIDDEN);

    let self_status_url = format!("/api/admin/users/{admin}/status");
    let self_status = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &self_status_url,
                &json!({ "active": false }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(self_status.status(), StatusCode::BAD_REQUEST);

    let reactivate = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &status_url,
                &json!({ "active": true }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(reactivate.status(), StatusCode::OK);

    let still_revoked = router
        .handle(with_token(get(&router, &db, "/api/me"), &user_token)?)
        .await?;
    assert_eq!(still_revoked.status(), StatusCode::UNAUTHORIZED);

    let new_login = login(&router, &db, "jperez", "clave-segura-123").await?;
    let new_token = string_field(&new_login, "token")?.to_owned();

    let logout = router
        .handle(with_token(
            post(&router, &db, "/api/auth/logout"),
            &new_token,
        )?)
        .await?;
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);

    let logged_out = router
        .handle(with_token(get(&router, &db, "/api/me"), &new_token)?)
        .await?;
    assert_eq!(logged_out.status(), StatusCode::UNAUTHORIZED);

    let malformed_bearer = {
        let mut request = get(&router, &db, "/api/me");
        request
            .headers_mut()
            .insert(AUTHORIZATION, HeaderValue::from_static("NotBearer token"));
        router.handle(request).await?
    };
    assert_eq!(malformed_bearer.status(), StatusCode::UNAUTHORIZED);

    let invalid_path = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                "/api/admin/users/not-a-number/role",
                &json!({ "role": "user" }),
            ),
            &admin_token,
        )?)
        .await;
    match invalid_path {
        Ok(response) => assert!(response.status().is_client_error()),
        Err(error) => assert!(error.status_code().is_client_error()),
    }

    let mut malformed_json = json_request(
        &router,
        &db,
        Method::POST,
        "/api/auth/login",
        &json!({ "username": "admin", "password": "x" }),
    );
    *malformed_json.body_mut() = Body::fixed("{bad");
    let malformed_json = router.handle(malformed_json).await;
    match malformed_json {
        Ok(response) => assert_eq!(response.status(), StatusCode::BAD_REQUEST),
        Err(error) => assert_eq!(error.status_code(), StatusCode::BAD_REQUEST),
    }

    let health = router.handle(get(&router, &db, "/api/health")).await?;
    assert_eq!(health.status(), StatusCode::OK);

    Ok(())
}

fn emergency_code(value: &Value) -> cot::Result<String> {
    Ok(string_field(value, "code")?.to_owned())
}

fn emergency_id(value: &Value) -> cot::Result<i64> {
    integer_field(value, "id")
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn emergency_tracking_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let registration = json!({
        "username": "operador",
        "display_name": "Operador Municipal",
        "password": "clave-segura-123",
    });
    router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    let user_login = login(&router, &db, "operador", "clave-segura-123").await?;
    let user_token = string_field(&user_login, "token")?.to_owned();
    let admin_login = login(&router, &db, "admin", "admin1234").await?;
    let admin_token = string_field(&admin_login, "token")?.to_owned();

    let create = json!({
        "category": "incendio",
        "help_type": "alimentos",
        "title": "Incendio calle Prat",
        "address": "Prat 123, Temuco",
        "latitude": -38.7359,
        "longitude": -72.5904,
    });
    let created = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &create,
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json_body(created).await?;
    let code = emergency_code(&created)?;
    assert!(code.starts_with("TMO-"));
    assert_eq!(string_field(&created, "state")?, "recibida");
    let record = emergency_id(&created)?;

    let explicit = json!({
        "category": "inundacion",
        "help_type": "abrigo",
        "title": "Aniego sector norte",
        "address": "Avenida Norte 456, Temuco",
        "latitude": -38.71,
        "longitude": -72.6,
        "state": "entregada",
    });
    let explicit = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &explicit,
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(explicit.status(), StatusCode::CREATED);
    let explicit = json_body(explicit).await?;
    assert_eq!(string_field(&explicit, "state")?, "entregada");
    assert_ne!(emergency_code(&explicit)?, code);

    for invalid in [
        json!({"category": "volcan", "help_type": "alimentos", "title": "Algo", "address": "Calle 1", "latitude": -38.7, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "juguetes", "title": "Algo", "address": "Calle 1", "latitude": -38.7, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "Algo", "address": "Calle 1", "latitude": -38.7, "longitude": -72.5, "state": "archivada"}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "No", "address": "Calle 1", "latitude": -38.7, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "Caso 12.345.678-9", "address": "Calle 1", "latitude": -38.7, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "Algo", "address": "No", "latitude": -38.7, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "Algo", "address": "Calle 1", "latitude": 91.0, "longitude": -72.5}),
        json!({"category": "incendio", "help_type": "alimentos", "title": "Algo", "address": "Calle 1", "latitude": -38.7, "longitude": 181.0}),
    ] {
        let rejected = router
            .handle(with_token(
                json_request(
                    &router,
                    &db,
                    Method::POST,
                    "/api/admin/emergencies",
                    &invalid,
                ),
                &admin_token,
            )?)
            .await?;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    let user_create = router
        .handle(with_token(
            json_request(&router, &db, Method::POST, "/api/admin/emergencies", &create),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_create.status(), StatusCode::FORBIDDEN);

    let anonymous_create = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/admin/emergencies",
            &create,
        ))
        .await?;
    assert_eq!(anonymous_create.status(), StatusCode::UNAUTHORIZED);

    let listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/emergencies"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(listing.status(), StatusCode::OK);
    let listing = json_body(listing).await?;
    let records = listing
        .get("emergencies")
        .and_then(Value::as_array)
        .ok_or_else(|| test_error("missing emergencies array"))?;
    assert_eq!(records.len(), 2);

    let user_listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/emergencies"),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_listing.status(), StatusCode::FORBIDDEN);

    let anonymous_listing = router
        .handle(get(&router, &db, "/api/admin/emergencies"))
        .await?;
    assert_eq!(anonymous_listing.status(), StatusCode::UNAUTHORIZED);

    let fields_url = format!("/api/admin/emergencies/{record}");
    let edited = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &fields_url,
                &json!({"title": "Incendio calle Prat 123", "help_type": "abrigo", "address": "Prat 123, Temuco", "latitude": -38.736, "longitude": -72.591}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(edited.status(), StatusCode::OK);
    let edited = json_body(edited).await?;
    assert_eq!(string_field(&edited, "title")?, "Incendio calle Prat 123");
    assert_eq!(string_field(&edited, "help_type")?, "abrigo");
    assert_eq!(string_field(&edited, "address")?, "Prat 123, Temuco");

    let invalid_edit = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &fields_url,
                &json!({"category": "volcan"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(invalid_edit.status(), StatusCode::BAD_REQUEST);

    let invalid_location_edit = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &fields_url,
                &json!({"latitude": 91.0}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(invalid_location_edit.status(), StatusCode::BAD_REQUEST);

    let missing_edit = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                "/api/admin/emergencies/999999",
                &json!({"title": "Otro título"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(missing_edit.status(), StatusCode::NOT_FOUND);

    let state_url = format!("/api/admin/emergencies/{record}/state");
    let advanced = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &state_url,
                &json!({"state": "en_proceso"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(advanced.status(), StatusCode::OK);
    assert_eq!(
        string_field(&json_body(advanced).await?, "state")?,
        "en_proceso"
    );

    let corrected = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &state_url,
                &json!({"state": "recibida"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(corrected.status(), StatusCode::OK);

    let invalid_state = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &state_url,
                &json!({"state": "archivada"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(invalid_state.status(), StatusCode::BAD_REQUEST);

    let promote = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &format!("/api/admin/users/{}/role", user_id(&user_login)?),
                &json!({"role": "admin"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(promote.status(), StatusCode::OK);

    let cross_edit = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &state_url,
                &json!({"state": "entregada"}),
            ),
            &user_token,
        )?)
        .await?;
    assert_eq!(cross_edit.status(), StatusCode::OK);
    assert_eq!(
        string_field(&json_body(cross_edit).await?, "state")?,
        "entregada"
    );

    let lookup_url = format!("/api/emergencies/lookup?code={code}");
    let lookup = router.handle(get(&router, &db, &lookup_url)).await?;
    assert_eq!(lookup.status(), StatusCode::OK);
    let public = json_body(lookup).await?;
    assert_eq!(string_field(&public, "code")?, code);
    assert_eq!(string_field(&public, "category")?, "incendio");
    assert_eq!(string_field(&public, "help_type")?, "abrigo");
    assert_eq!(string_field(&public, "title")?, "Incendio calle Prat 123");
    assert_eq!(string_field(&public, "address")?, "Prat 123, Temuco");
    assert_eq!(string_field(&public, "state")?, "entregada");
    assert_eq!(
        float_field(&public, "latitude")?.to_bits(),
        (-38.736f64).to_bits()
    );
    assert_eq!(
        float_field(&public, "longitude")?.to_bits(),
        (-72.591f64).to_bits()
    );
    let object = public
        .as_object()
        .ok_or_else(|| test_error("lookup response is not an object"))?;
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "address",
            "category",
            "code",
            "created_at",
            "delivered",
            "help_type",
            "latitude",
            "longitude",
            "macrosector",
            "state",
            "title",
            "updated_at",
        ]
    );

    let lower = code.to_lowercase();
    let lower_lookup = router
        .handle(get(
            &router,
            &db,
            &format!("/api/emergencies/lookup?code={lower}"),
        ))
        .await?;
    assert_eq!(lower_lookup.status(), StatusCode::OK);

    let spaced = code.replace('-', "+");
    let spaced_lookup = router
        .handle(get(
            &router,
            &db,
            &format!("/api/emergencies/lookup?code={spaced}"),
        ))
        .await?;
    // `+` decodes to a space in query strings; normalization strips it.
    assert_eq!(spaced_lookup.status(), StatusCode::OK);

    for unknown in [
        "/api/emergencies/lookup?code=TMO-AAAA-AAAA",
        "/api/emergencies/lookup?code=nope",
        "/api/emergencies/lookup?code=%20%20",
    ] {
        let missing = router.handle(get(&router, &db, unknown)).await?;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    let wrong_method = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            &lookup_url,
            &json!({}),
        ))
        .await;
    match wrong_method {
        Ok(response) => assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED),
        Err(error) => assert_eq!(error.status_code(), StatusCode::METHOD_NOT_ALLOWED),
    }

    let health = router.handle(get(&router, &db, "/api/health")).await?;
    assert_eq!(health.status(), StatusCode::OK);

    Ok(())
}

async fn stock_item_id(router: &Router, db: &Database, token: &str, body: &Value) -> cot::Result<i64> {
    let response = router
        .handle(with_token(
            json_request(
                router,
                db,
                Method::POST,
                "/api/admin/stock/items",
                body,
            ),
            token,
        )?)
        .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    integer_field(&json_body(response).await?, "id")
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn stock_tracking_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let registration = json!({
        "username": "bodeguero",
        "display_name": "Bodeguero Municipal",
        "password": "clave-segura-123",
    });
    router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    let user_token = string_field(&login(&router, &db, "bodeguero", "clave-segura-123").await?, "token")?.to_owned();
    let admin_token = string_field(&login(&router, &db, "admin", "admin1234").await?, "token")?.to_owned();

    let item = stock_item_id(
        &router,
        &db,
        &admin_token,
        &json!({
            "name": "Colchoneta 1 plaza",
            "unit": "unidad",
            "category": "abrigo",
            "quantity": 50,
            "threshold": 10,
        }),
    )
    .await?;

    let duplicate = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/items",
                &json!({
                    "name": "Colchoneta 1 plaza",
                    "unit": "unidad",
                    "category": "abrigo",
                    "quantity": 5,
                    "threshold": 1,
                }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);

    for invalid in [
        json!({"name": "X", "unit": "u", "category": "abrigo", "quantity": 1, "threshold": 0}),
        json!({"name": "Dinero", "unit": "peso", "category": "dinero", "quantity": 1, "threshold": 0}),
        json!({"name": "Arroz", "unit": "saco", "category": "alimentos", "quantity": -1, "threshold": 0}),
    ] {
        let rejected = router
            .handle(with_token(
                json_request(&router, &db, Method::POST, "/api/admin/stock/items", &invalid),
                &admin_token,
            )?)
            .await?;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    let user_create = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/items",
                &json!({"name": "Frazada", "unit": "unidad", "category": "abrigo", "quantity": 1, "threshold": 0}),
            ),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_create.status(), StatusCode::FORBIDDEN);

    let anonymous_list = router.handle(get(&router, &db, "/api/admin/stock/items")).await?;
    assert_eq!(anonymous_list.status(), StatusCode::UNAUTHORIZED);

    let listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stock/items"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(listing.status(), StatusCode::OK);
    let listing = json_body(listing).await?;
    let items = array_field(&listing, "items")?;
    assert_eq!(items.len(), 1);
    assert_eq!(string_field(first_element(items)?, "name")?, "Colchoneta 1 plaza");

    let low_only = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stock/items?low_only=true"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(low_only.status(), StatusCode::OK);
    assert!(array_field(&json_body(low_only).await?, "items")?.is_empty());

    let purchase = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/movements",
                &json!({"item_id": item, "delta": 20, "reason": "compra", "note": "Reasignación oficio 123"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(purchase.status(), StatusCode::CREATED);

    let overdraw = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/movements",
                &json!({"item_id": item, "delta": -1000, "reason": "entrega"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(overdraw.status(), StatusCode::BAD_REQUEST);

    for invalid in [
        json!({"item_id": item, "delta": 0, "reason": "ajuste"}),
        json!({"item_id": item, "delta": 1, "reason": "robo"}),
    ] {
        let rejected = router
            .handle(with_token(
                json_request(&router, &db, Method::POST, "/api/admin/stock/movements", &invalid),
                &admin_token,
            )?)
            .await?;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    let missing_movement = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/movements",
                &json!({"item_id": 999_999, "delta": -1, "reason": "entrega"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(missing_movement.status(), StatusCode::NOT_FOUND);

    // Quantity is 50 + 20; the over-draw and invalid writes moved nothing.
    let listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stock/items"),
            &admin_token,
        )?)
        .await?;
    let body = json_body(listing).await?;
    let items = array_field(&body, "items")?;
    assert_eq!(integer_field(first_element(items)?, "quantity")?, 70);

    let frazada = stock_item_id(
        &router,
        &db,
        &admin_token,
        &json!({
            "name": "Frazada polar",
            "unit": "unidad",
            "category": "abrigo",
            "quantity": 2,
            "threshold": 5,
        }),
    )
    .await?;

    let low_only = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stock/items?low_only=true"),
            &admin_token,
        )?)
        .await?;
    let body = json_body(low_only).await?;
    let low_items = array_field(&body, "items")?;
    assert_eq!(low_items.len(), 1);
    assert_eq!(string_field(first_element(low_items)?, "name")?, "Frazada polar");

    let retired = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &format!("/api/admin/stock/items/{frazada}"),
                &json!({"active": false}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(retired.status(), StatusCode::OK);

    let retired_movement = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/movements",
                &json!({"item_id": frazada, "delta": -1, "reason": "entrega"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(retired_movement.status(), StatusCode::BAD_REQUEST);

    let renamed = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &format!("/api/admin/stock/items/{item}"),
                &json!({"threshold": 15}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(renamed.status(), StatusCode::OK);
    assert_eq!(
        integer_field(&json_body(renamed).await?, "threshold")?,
        15
    );

    // An emergency to deliver to.
    let created = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &json!({
                    "category": "incendio",
                    "help_type": "abrigo",
                    "title": "Incendio calle Sur",
                    "address": "Calle Sur 1",
                    "latitude": -38.7,
                    "longitude": -72.5,
                }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json_body(created).await?;
    let emergency = integer_field(&created, "id")?;
    let code = string_field(&created, "code")?.to_owned();

    let delivery_url = format!("/api/admin/emergencies/{emergency}/deliveries");
    let delivered = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                &delivery_url,
                &json!({"lines": [{"item_id": item, "quantity": 4}]}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(delivered.status(), StatusCode::OK);
    let delivered = json_body(delivered).await?;
    assert_eq!(string_field(&delivered, "state")?, "recibida");
    let lines = array_field(&delivered, "delivered")?;
    assert_eq!(lines.len(), 1);
    let first = lines
        .first()
        .ok_or_else(|| test_error("missing delivered line"))?;
    assert_eq!(string_field(first, "item")?, "Colchoneta 1 plaza");
    assert_eq!(integer_field(first, "quantity")?, 4);

    // Stock dropped 70 -> 66; state untouched.
    let listing = router
        .handle(with_token(
            get(&router, &db, "/api/admin/stock/items"),
            &admin_token,
        )?)
        .await?;
    let body = json_body(listing).await?;
    let items = array_field(&body, "items")?;
    let colchoneta = items
        .iter()
        .find(|entry| {
            string_field(entry, "name").is_ok_and(|name| name == "Colchoneta 1 plaza")
        })
        .ok_or_else(|| test_error("missing colchoneta"))?;
    assert_eq!(integer_field(colchoneta, "quantity")?, 66);

    // Compensating adjustment: recount found 4 more units.
    let ajuste = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/stock/movements",
                &json!({"item_id": item, "delta": 4, "reason": "ajuste", "note": "Recuento"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(ajuste.status(), StatusCode::CREATED);

    // Short stock: nothing moves, nothing is recorded.
    let short = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                &delivery_url,
                &json!({"lines": [{"item_id": item, "quantity": 1000}]}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(short.status(), StatusCode::BAD_REQUEST);

    for invalid in [
        json!({"lines": []}),
        json!({"lines": [{"item_id": item, "quantity": 0}]}),
        json!({"lines": [{"item_id": 999_999, "quantity": 1}]}),
        json!({"lines": [{"item_id": frazada, "quantity": 1}]}),
    ] {
        let rejected = router
            .handle(with_token(
                json_request(&router, &db, Method::POST, &delivery_url, &invalid),
                &admin_token,
            )?)
            .await?;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    let user_delivery = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                &delivery_url,
                &json!({"lines": [{"item_id": item, "quantity": 1}]}),
            ),
            &user_token,
        )?)
        .await?;
    assert_eq!(user_delivery.status(), StatusCode::FORBIDDEN);

    let anonymous_delivery = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            &delivery_url,
            &json!({"lines": [{"item_id": item, "quantity": 1}]}),
        ))
        .await?;
    assert_eq!(anonymous_delivery.status(), StatusCode::UNAUTHORIZED);

    // Public lookup shows the delivered lines.
    let lookup = router
        .handle(get(
            &router,
            &db,
            &format!("/api/emergencies/lookup?code={code}"),
        ))
        .await?;
    assert_eq!(lookup.status(), StatusCode::OK);
    let public = json_body(lookup).await?;
    let lines = array_field(&public, "delivered")?;
    assert_eq!(lines.len(), 1);
    let first = lines
        .first()
        .ok_or_else(|| test_error("missing public delivered line"))?;
    assert_eq!(string_field(first, "item")?, "Colchoneta 1 plaza");
    assert_eq!(integer_field(first, "quantity")?, 4);
    let keys: Vec<&str> = public
        .as_object()
        .ok_or_else(|| test_error("lookup response is not an object"))?
        .keys()
        .map(String::as_str)
        .collect::<Vec<&str>>();
    let mut sorted = keys;
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        vec![
            "address",
            "category",
            "code",
            "created_at",
            "delivered",
            "help_type",
            "latitude",
            "longitude",
            "macrosector",
            "state",
            "title",
            "updated_at",
        ]
    );

    Ok(())
}

#[cot::test]
async fn macrosectores_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let raw = router
        .handle(get(&router, &db, "/api/geo/macrosectores"))
        .await?;
    assert_eq!(raw.status(), StatusCode::OK);
    let content_type = raw
        .headers()
        .get(cot::http::header::CONTENT_TYPE)
        .ok_or_else(|| test_error("missing content type"))?;
    assert!(content_type
        .to_str()
        .map_err(|_| test_error("content type is not a string"))?
        .contains("geo+json"));
    let raw_body = raw.into_body().into_bytes().await?;
    let raw_json: Value =
        serde_json::from_slice(&raw_body).map_err(|error| test_error(error.to_string()))?;
    assert_eq!(
        raw_json
            .get("features")
            .and_then(Value::as_array)
            .ok_or_else(|| test_error("missing features array"))?
            .len(),
        10
    );

    let listing = router.handle(get(&router, &db, "/api/macrosectores")).await?;
    assert_eq!(listing.status(), StatusCode::OK);
    let listing = json_body(listing).await?;
    let items = array_field(&listing, "macrosectores")?;
    assert_eq!(items.len(), 10);
    let first = first_element(items)?;
    let keys: Vec<&str> = first
        .as_object()
        .ok_or_else(|| test_error("sector is not an object"))?
        .keys()
        .map(String::as_str)
        .collect::<Vec<&str>>();
    let mut sorted = keys;
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        vec!["area_km2", "id", "name", "num_uveci", "pob_total"]
    );
    assert!(items
        .iter()
        .any(|item| string_field(item, "name").is_ok_and(|name| name == "CENTRO")));

    let inside = router
        .handle(get(
            &router,
            &db,
            "/api/macrosectores/locate?lat=-38.7397&lng=-72.5901",
        ))
        .await?;
    assert_eq!(inside.status(), StatusCode::OK);
    let inside = json_body(inside).await?;
    let sector = inside
        .get("macrosector")
        .ok_or_else(|| test_error("missing macrosector"))?;
    assert_eq!(string_field(sector, "name")?, "CENTRO");

    let outside = router
        .handle(get(
            &router,
            &db,
            "/api/macrosectores/locate?lat=-38.70&lng=-73.0",
        ))
        .await?;
    assert_eq!(outside.status(), StatusCode::OK);
    assert!(json_body(outside)
        .await?
        .get("macrosector")
        .ok_or_else(|| test_error("missing macrosector"))?
        .is_null());

    let invalid = router
        .handle(get(
            &router,
            &db,
            "/api/macrosectores/locate?lat=95.0&lng=-72.5"
        ))
        .await?;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

    let wrong_method = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/macrosectores/locate?lat=-38.7397&lng=-72.5901",
            &json!({}),
        ))
        .await;
    match wrong_method {
        Ok(response) => assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED),
        Err(error) => assert_eq!(error.status_code(), StatusCode::METHOD_NOT_ALLOWED),
    }

    let health = router.handle(get(&router, &db, "/api/health")).await?;
    assert_eq!(health.status(), StatusCode::OK);

    Ok(())
}

fn optional_string(value: &Value, key: &str) -> cot::Result<Option<String>> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(test_error(format!("field `{key}` is not a string or null"))),
    }
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn emergency_macrosector_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();
    let admin_token = string_field(&login(&router, &db, "admin", "admin1234").await?, "token")?.to_owned();

    let created = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &json!({
                    "category": "incendio",
                    "help_type": "alimentos",
                    "title": "Incendio centro",
                    "address": "Prat 1, Temuco",
                    "latitude": -38.7397,
                    "longitude": -72.5901,
                }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json_body(created).await?;
    assert_eq!(
        optional_string(&created, "macrosector")?,
        Some("centro".to_owned())
    );
    let emergency = integer_field(&created, "id")?;
    let code = string_field(&created, "code")?.to_owned();

    let lookup = router
        .handle(get(
            &router,
            &db,
            &format!("/api/emergencies/lookup?code={code}"),
        ))
        .await?;
    assert_eq!(lookup.status(), StatusCode::OK);
    assert_eq!(
        optional_string(&json_body(lookup).await?, "macrosector")?,
        Some("centro".to_owned())
    );

    let outside = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &json!({
                    "category": "temporal",
                    "help_type": "abrigo",
                    "title": "Caso en el mar",
                    "address": "Alta mar",
                    "latitude": -38.70,
                    "longitude": -73.0,
                }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(outside.status(), StatusCode::CREATED);
    assert_eq!(
        optional_string(&json_body(outside).await?, "macrosector")?,
        None
    );

    let fields_url = format!("/api/admin/emergencies/{emergency}");
    let renamed = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &fields_url,
                &json!({"title": "Incendio centro actualizado"}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(renamed.status(), StatusCode::OK);
    assert_eq!(
        optional_string(&json_body(renamed).await?, "macrosector")?,
        Some("centro".to_owned())
    );

    let moved = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::PATCH,
                &fields_url,
                &json!({"latitude": -38.7649, "longitude": -72.7649}),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(moved.status(), StatusCode::OK);
    assert_eq!(
        optional_string(&json_body(moved).await?, "macrosector")?,
        Some("labranza".to_owned())
    );

    Ok(())
}

#[cot::test]
async fn cors_allows_localhost_and_rejects_unknown_origins() -> cot::Result<()> {
    use std::sync::Arc;

    use cot::http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, ORIGIN};
    use cot::router::RouterService;
    use tower::{Layer, ServiceExt};

    let (database, router) = setup().await?;
    let db = database.database();

    let origins = vec![
        "http://localhost:5173"
            .parse::<HeaderValue>()
            .map_err(cot::Error::wrap)?,
    ];
    let layer = crate::cors::cors_layer_with(origins);

    let service = layer.layer(RouterService::new(Arc::new(router.clone())));
    let mut preflight = get(&router, &db, "/api/health");
    preflight
        .headers_mut()
        .insert(ORIGIN, HeaderValue::from_static("http://localhost:5173"));
    preflight.headers_mut().insert(
        cot::http::header::ACCESS_CONTROL_REQUEST_METHOD,
        HeaderValue::from_static("POST"),
    );
    *preflight.method_mut() = Method::OPTIONS;

    let response = service
        .oneshot(preflight)
        .await
        .map_err(cot::Error::wrap)?;
    assert_eq!(
        response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("http://localhost:5173")
    );

    let layer = crate::cors::cors_layer_with(vec![
        "http://localhost:5173"
            .parse::<HeaderValue>()
            .map_err(cot::Error::wrap)?,
    ]);
    let service = layer.layer(RouterService::new(Arc::new(router.clone())));
    let mut evil = get(&router, &db, "/api/health");
    evil.headers_mut()
        .insert(ORIGIN, HeaderValue::from_static("https://evil.example"));
    let response = service.oneshot(evil).await.map_err(cot::Error::wrap)?;
    assert!(
        response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none(),
        "unknown origins must not receive an allow-origin header"
    );

    Ok(())
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn money_aid_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let registration = json!({
        "username": "asistente",
        "display_name": "Asistente Social",
        "password": "clave-segura-123",
    });
    router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    let user_token = string_field(
        &login(&router, &db, "asistente", "clave-segura-123").await?,
        "token",
    )?
    .to_owned();
    let admin_token =
        string_field(&login(&router, &db, "admin", "admin1234").await?, "token")?.to_owned();

    let create = json!({
        "category": "incendio",
        "help_type": "alimentos",
        "title": "Caso con ayuda mixta",
        "address": "Prat 123, Temuco",
        "latitude": -38.7397,
        "longitude": -72.5901,
    });
    let created = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies",
                &create,
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json_body(created).await?;
    let record = emergency_id(&created)?;
    let code = emergency_code(&created)?;

    let money_url = format!("/api/admin/emergencies/{record}/money-deliveries");
    let recorded = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                &money_url,
                &json!({ "amount_clp": 180_000, "note": "Transferencia BancoEstado" }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(recorded.status(), StatusCode::CREATED);
    let recorded = json_body(recorded).await?;
    assert_eq!(string_field(&recorded, "emergency_code")?, code);
    assert_eq!(integer_field(&recorded, "amount_clp")?, 180_000);
    assert_eq!(string_field(&recorded, "reason")?, "entrega");

    let stored = MoneyMovement::objects().all(&db).await?;
    assert_eq!(stored.len(), 1);
    let Some(stored) = stored.first() else {
        return Err(test_error("money movement was not stored"));
    };
    assert_eq!(stored.emergency_code, code);
    assert_eq!(stored.amount_clp, 180_000);

    let reloaded = query!(Emergency, $id == record).get(&db).await?;
    let Some(reloaded) = reloaded else {
        return Err(test_error("emergency disappeared"));
    };
    assert_eq!(reloaded.state(), crate::models::EmergencyState::Recibida);
    assert!(StockItem::objects().all(&db).await?.is_empty());
    assert!(StockMovement::objects().all(&db).await?.is_empty());

    for invalid in [
        json!({ "amount_clp": 0 }),
        json!({ "amount_clp": -1 }),
        json!({ "amount_clp": 100.5 }),
        json!({}),
    ] {
        let rejected = router
            .handle(with_token(
                json_request(&router, &db, Method::POST, &money_url, &invalid),
                &admin_token,
            )?)
            .await;
        match rejected {
            Ok(response) => assert_eq!(response.status(), StatusCode::BAD_REQUEST),
            Err(error) => assert_eq!(error.status_code(), StatusCode::BAD_REQUEST),
        }
    }

    let missing = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                "/api/admin/emergencies/999999/money-deliveries",
                &json!({ "amount_clp": 1_000 }),
            ),
            &admin_token,
        )?)
        .await?;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let forbidden = router
        .handle(with_token(
            json_request(
                &router,
                &db,
                Method::POST,
                &money_url,
                &json!({ "amount_clp": 1_000 }),
            ),
            &user_token,
        )?)
        .await?;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let anonymous = router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            &money_url,
            &json!({ "amount_clp": 1_000 }),
        ))
        .await?;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    Ok(())
}

async fn insert_emergency(
    db: &Database,
    code: &str,
    category: &str,
    help_type: &str,
    macrosector: Option<&str>,
    state: &str,
    created_at: chrono::NaiveDateTime,
) -> cot::Result<()> {
    let mut record = Emergency {
        id: Auto::auto(),
        code: code.to_owned(),
        category: category.to_owned(),
        help_type: help_type.to_owned(),
        title: format!("Caso {code}"),
        address: "Calle de prueba 123".to_owned(),
        latitude: 0.0,
        longitude: 0.0,
        macrosector: macrosector.map(str::to_owned),
        delivered: "[]".to_owned(),
        state: state.to_owned(),
        created_by: 1,
        created_at,
        updated_at: created_at,
    };
    record.save(db).await?;
    Ok(())
}

async fn insert_stock_movement(
    db: &Database,
    emergency_code: Option<&str>,
    delta: i64,
    reason: &str,
    created_at: chrono::NaiveDateTime,
) -> cot::Result<()> {
    let mut movement = StockMovement {
        id: Auto::auto(),
        item_id: 1,
        delta,
        reason: reason.to_owned(),
        note: None,
        emergency_code: emergency_code.map(str::to_owned),
        created_by: 1,
        created_at,
    };
    movement.save(db).await?;
    Ok(())
}

async fn insert_money_movement(
    db: &Database,
    emergency_code: &str,
    amount_clp: i64,
    created_at: chrono::NaiveDateTime,
) -> cot::Result<()> {
    let mut movement = MoneyMovement {
        id: Auto::auto(),
        emergency_code: emergency_code.to_owned(),
        amount_clp,
        reason: MONEY_REASON_ENTREGA.to_owned(),
        note: None,
        created_by: 1,
        created_at,
    };
    movement.save(db).await?;
    Ok(())
}

#[cot::test]
#[allow(clippy::too_many_lines)]
async fn dashboard_reporting_flow() -> cot::Result<()> {
    let (database, router) = setup().await?;
    let db = database.database();

    let registration = json!({
        "username": "reportes",
        "display_name": "Encargado de Reportes",
        "password": "clave-segura-123",
    });
    router
        .handle(json_request(
            &router,
            &db,
            Method::POST,
            "/api/auth/register",
            &registration,
        ))
        .await?;
    let user_token =
        string_field(&login(&router, &db, "reportes", "clave-segura-123").await?, "token")?
            .to_owned();
    let admin_token =
        string_field(&login(&router, &db, "admin", "admin1234").await?, "token")?.to_owned();

    let now = chrono::Utc::now().naive_utc();
    let current = now
        .checked_sub_signed(chrono::Duration::days(1))
        .ok_or_else(|| test_error("could not build current date"))?;
    let previous = now
        .checked_sub_signed(chrono::Duration::days(40))
        .ok_or_else(|| test_error("could not build previous date"))?;

    insert_emergency(
        &db,
        "TMO-TST1-AAAA",
        "incendio",
        "alimentos",
        Some("centro"),
        "entregada",
        current,
    )
    .await?;
    insert_emergency(
        &db,
        "TMO-TST1-BBBB",
        "temporal",
        "abrigo",
        Some("centro"),
        "en_proceso",
        previous,
    )
    .await?;
    insert_emergency(
        &db,
        "TMO-TST1-CCCC",
        "otro",
        "dinero",
        Some("pedro-de-valdivia"),
        "recibida",
        current,
    )
    .await?;
    insert_emergency(
        &db,
        "TMO-TST1-DDDD",
        "inundacion",
        "higiene",
        None,
        "recibida",
        current,
    )
    .await?;
    insert_emergency(
        &db,
        "TMO-TST1-EEEE",
        "terremoto",
        "materiales",
        Some("costanera-del-cautin"),
        "recibida",
        current,
    )
    .await?;

    insert_stock_movement(&db, Some("TMO-TST1-AAAA"), -10, REASON_ENTREGA, current).await?;
    insert_stock_movement(&db, Some("TMO-TST1-BBBB"), -5, REASON_ENTREGA, current).await?;
    insert_stock_movement(&db, Some("TMO-TST1-DDDD"), -3, REASON_ENTREGA, current).await?;
    insert_stock_movement(&db, Some("TMO-TST1-EEEE"), -4, REASON_ENTREGA, current).await?;
    insert_stock_movement(&db, None, -99, REASON_ENTREGA, current).await?;
    insert_stock_movement(&db, Some("TMO-TST1-AAAA"), -7, REASON_AJUSTE, current).await?;

    insert_money_movement(&db, "TMO-TST1-AAAA", 50_000, current).await?;
    insert_money_movement(&db, "TMO-TST1-CCCC", 180_000, current).await?;
    insert_money_movement(&db, "TMO-TST1-DDDD", 20_000, current).await?;
    insert_money_movement(&db, "TMO-NONE-0000", 999_999, current).await?;

    let response = router
        .handle(with_token(
            get(&router, &db, "/api/admin/dashboard?months=3"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await?;

    let meta = body
        .get("meta")
        .ok_or_else(|| test_error("missing meta"))?;
    assert_eq!(string_field(meta, "timezone")?, "America/Santiago");
    assert_eq!(integer_field(meta, "months")?, 3);
    assert_eq!(string_field(meta, "ranking_scope")?, "city");

    let totals = body
        .get("totals")
        .ok_or_else(|| test_error("missing totals"))?;
    assert_eq!(integer_field(totals, "requests")?, 5);
    assert_eq!(integer_field(totals, "delivered")?, 1);
    assert_eq!(integer_field(totals, "product_units")?, 22);
    assert_eq!(integer_field(totals, "product_deliveries")?, 4);
    assert_eq!(integer_field(totals, "money_deliveries")?, 3);
    assert_eq!(integer_field(totals, "delivered_units")?, 25);
    assert_eq!(integer_field(totals, "amount_clp")?, 250_000);

    let by_need = array_field(&body, "by_need")?;
    assert_eq!(sum_integer_field(by_need, "count"), 5);
    let alimentos = find_row(by_need, "help_type", "alimentos")
        .ok_or_else(|| test_error("missing alimentos need"))?;
    assert_eq!(integer_field(alimentos, "count")?, 1);

    let by_category = array_field(&body, "by_category")?;
    assert_eq!(sum_integer_field(by_category, "count"), 5);

    let status = array_field(&body, "status")?;
    assert_eq!(sum_integer_field(status, "count"), 5);
    let delivered = find_row(status, "state", "entregada")
        .ok_or_else(|| test_error("missing delivered state"))?;
    assert_eq!(integer_field(delivered, "count")?, 1);

    let monthly = array_field(&body, "monthly")?;
    assert_eq!(monthly.len(), 3);
    assert_eq!(sum_integer_field(monthly, "requests"), 5);
    let months_with_data = monthly
        .iter()
        .filter(|row| row.get("requests").and_then(Value::as_i64).unwrap_or(0) > 0)
        .count();
    assert!(months_with_data >= 2, "expected at least two months with data");

    let heatmap = body
        .get("heatmap")
        .ok_or_else(|| test_error("missing heatmap"))?;
    let hours = array_field(heatmap, "hours")?;
    assert_eq!(hours.len(), 24);
    let heat_rows = array_field(heatmap, "rows")?;
    assert_eq!(heat_rows.len(), 7);
    let mut heat_total = 0_i64;
    for row in heat_rows {
        let cells = array_field(row, "cells")?;
        heat_total = heat_total.saturating_add(sum_integer_field(cells, "count"));
    }
    assert_eq!(heat_total, 5);

    let coverage = body
        .get("coverage")
        .ok_or_else(|| test_error("missing coverage"))?;
    assert_eq!(integer_field(coverage, "located")?, 4);
    assert_eq!(integer_field(coverage, "unlocated")?, 1);

    let by_delivery_need = array_field(&body, "by_delivery_need")?;
    assert_eq!(sum_integer_field(by_delivery_need, "product_units"), 22);
    assert_eq!(sum_integer_field(by_delivery_need, "money_deliveries"), 3);
    assert_eq!(sum_integer_field(by_delivery_need, "amount_clp"), 250_000);
    let food_delivery = find_row(by_delivery_need, "help_type", "alimentos")
        .ok_or_else(|| test_error("missing alimentos delivery"))?;
    assert_eq!(integer_field(food_delivery, "product_units")?, 10);
    assert_eq!(integer_field(food_delivery, "product_deliveries")?, 1);
    assert_eq!(integer_field(food_delivery, "money_deliveries")?, 1);
    assert_eq!(integer_field(food_delivery, "delivered_units")?, 11);
    assert_eq!(integer_field(food_delivery, "amount_clp")?, 50_000);
    let money_delivery = find_row(by_delivery_need, "help_type", "dinero")
        .ok_or_else(|| test_error("missing money delivery"))?;
    assert_eq!(integer_field(money_delivery, "product_units")?, 0);
    assert_eq!(integer_field(money_delivery, "money_deliveries")?, 1);
    assert_eq!(integer_field(money_delivery, "delivered_units")?, 1);
    assert_eq!(integer_field(money_delivery, "amount_clp")?, 180_000);

    let by_sector = array_field(&body, "by_sector")?;
    assert_eq!(by_sector.len(), 11);
    let centro = find_row(by_sector, "macrosector", "centro")
        .ok_or_else(|| test_error("missing centro sector"))?;
    assert_eq!(integer_field(centro, "count")?, 2);
    assert_eq!(integer_field(centro, "product_units")?, 15);
    assert_eq!(integer_field(centro, "product_deliveries")?, 2);
    assert_eq!(integer_field(centro, "money_deliveries")?, 1);
    assert_eq!(integer_field(centro, "delivered_units")?, 16);
    assert_eq!(integer_field(centro, "amount_clp")?, 50_000);
    let pedro = find_row(by_sector, "macrosector", "pedro-de-valdivia")
        .ok_or_else(|| test_error("missing pedro sector"))?;
    assert_eq!(integer_field(pedro, "count")?, 1);
    assert_eq!(integer_field(pedro, "amount_clp")?, 180_000);
    let sin_sector = find_row(by_sector, "name", "Sin sector")
        .ok_or_else(|| test_error("missing sin sector"))?;
    assert_eq!(integer_field(sin_sector, "count")?, 1);
    assert_eq!(integer_field(sin_sector, "product_units")?, 3);
    assert_eq!(integer_field(sin_sector, "money_deliveries")?, 1);
    assert_eq!(integer_field(sin_sector, "delivered_units")?, 4);
    assert_eq!(integer_field(sin_sector, "amount_clp")?, 20_000);
    let costanera = find_row(by_sector, "macrosector", "costanera-del-cautin")
        .ok_or_else(|| test_error("missing costanera sector"))?;
    assert_eq!(integer_field(costanera, "count")?, 1);
    assert_eq!(integer_field(costanera, "product_units")?, 4);
    assert_eq!(integer_field(costanera, "delivered_units")?, 4);
    assert_eq!(
        by_sector
            .last()
            .and_then(|row| row.get("name"))
            .and_then(Value::as_str),
        Some("Sin sector")
    );

    let scoped = router
        .handle(with_token(
            get(&router, &db, "/api/admin/dashboard?months=3&sector=centro"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(scoped.status(), StatusCode::OK);
    let scoped = json_body(scoped).await?;
    let scoped_totals = scoped
        .get("totals")
        .ok_or_else(|| test_error("missing scoped totals"))?;
    assert_eq!(integer_field(scoped_totals, "requests")?, 2);
    assert_eq!(integer_field(scoped_totals, "delivered")?, 1);
    assert_eq!(integer_field(scoped_totals, "product_units")?, 15);
    assert_eq!(integer_field(scoped_totals, "money_deliveries")?, 1);
    assert_eq!(integer_field(scoped_totals, "delivered_units")?, 16);
    assert_eq!(integer_field(scoped_totals, "amount_clp")?, 50_000);
    let scoped_sector = array_field(&scoped, "by_sector")?;
    assert_eq!(scoped_sector.len(), 11);
    let scoped_pedro = find_row(scoped_sector, "macrosector", "pedro-de-valdivia")
        .ok_or_else(|| test_error("missing citywide pedro row"))?;
    assert_eq!(integer_field(scoped_pedro, "count")?, 1);

    let alias = router
        .handle(with_token(
            get(&router, &db, "/api/admin/dashboard?months=3&sector=costanera"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(alias.status(), StatusCode::OK);
    let alias = json_body(alias).await?;
    let alias_meta = alias
        .get("meta")
        .ok_or_else(|| test_error("missing alias meta"))?;
    assert_eq!(
        string_field(alias_meta, "sector")?,
        "costanera-del-cautin"
    );
    let alias_totals = alias
        .get("totals")
        .ok_or_else(|| test_error("missing alias totals"))?;
    assert_eq!(integer_field(alias_totals, "requests")?, 1);
    assert_eq!(integer_field(alias_totals, "product_units")?, 4);
    assert_eq!(integer_field(alias_totals, "delivered_units")?, 4);

    let empty = router
        .handle(with_token(
            get(&router, &db, "/api/admin/dashboard?months=3&sector=el-carmen"),
            &admin_token,
        )?)
        .await?;
    assert_eq!(empty.status(), StatusCode::OK);
    let empty = json_body(empty).await?;
    let empty_totals = empty
        .get("totals")
        .ok_or_else(|| test_error("missing empty totals"))?;
    assert_eq!(integer_field(empty_totals, "requests")?, 0);
    assert_eq!(array_field(&empty, "by_sector")?.len(), 11);
    assert!(array_field(&empty, "by_need")?.is_empty());
    assert!(array_field(&empty, "by_delivery_need")?.is_empty());

    for url in [
        "/api/admin/dashboard?months=0",
        "/api/admin/dashboard?months=13",
        "/api/admin/dashboard?months=abc",
        "/api/admin/dashboard?sector=rural",
    ] {
        let rejected = router
            .handle(with_token(get(&router, &db, url), &admin_token)?)
            .await?;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    let forbidden = router
        .handle(with_token(
            get(&router, &db, "/api/admin/dashboard"),
            &user_token,
        )?)
        .await?;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let anonymous = router
        .handle(get(&router, &db, "/api/admin/dashboard"))
        .await?;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    Ok(())
}
