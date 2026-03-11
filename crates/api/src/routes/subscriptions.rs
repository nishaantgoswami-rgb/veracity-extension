//! Subscription and payment routes.

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::services::razorpay::{RazorpayClient, SubscriptionStatus};
use crate::AppState;

/// Subscription status response.
#[derive(Debug, Serialize)]
pub struct SubscriptionResponse {
    pub plan: String,
    pub status: String,
    pub current_period_end: Option<String>,
    pub cancel_at_period_end: bool,
}

/// Pricing response for a country.
#[derive(Debug, Serialize)]
pub struct PricingResponse {
    pub country: String,
    pub currency: String,
    pub plans: Vec<PlanPricing>,
}

#[derive(Debug, Serialize)]
pub struct PlanPricing {
    pub plan: String,
    pub amount: i32,
    pub formatted: String,
}

/// Create subscription request.
#[derive(Debug, Deserialize)]
pub struct CreateSubscriptionRequest {
    pub plan: String,
}

/// Create subscription response.
#[derive(Debug, Serialize)]
pub struct CreateSubscriptionResponse {
    pub subscription_id: String,
    pub checkout_url: String,
}

/// Country query parameter.
#[derive(Debug, Deserialize)]
pub struct CountryQuery {
    pub country: Option<String>,
}

/// GET /subscriptions/me - Get current user's subscription.
async fn get_subscription(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<SubscriptionResponse>> {
    // Ensure user has a subscription record
    state
        .payment_db
        .ensure_subscription(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let subscription = state
        .payment_db
        .get_subscription(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    match subscription {
        Some(sub) => Ok(Json(SubscriptionResponse {
            plan: sub.plan,
            status: sub.status,
            current_period_end: sub.current_period_end,
            cancel_at_period_end: false,
        })),
        None => Ok(Json(SubscriptionResponse {
            plan: "free".to_string(),
            status: "active".to_string(),
            current_period_end: None,
            cancel_at_period_end: false,
        })),
    }
}

/// GET /subscriptions/pricing - Get pricing for a country.
async fn get_pricing(
    State(state): State<AppState>,
    Query(query): Query<CountryQuery>,
) -> ApiResult<Json<PricingResponse>> {
    let country = query.country.unwrap_or_else(|| "XX".to_string());

    let pricing: Vec<(String, i32, String)> = sqlx::query_as(
        r#"
        SELECT plan, amount, currency
        FROM pricing
        WHERE country_code = ? OR country_code = 'XX'
        ORDER BY CASE WHEN country_code = ? THEN 0 ELSE 1 END, plan
        "#,
    )
    .bind(&country)
    .bind(&country)
    .fetch_all(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    if pricing.is_empty() {
        return Err(ApiError::NotFound("No pricing found".into()));
    }

    let currency = pricing
        .first()
        .map(|(_, _, c)| c.clone())
        .unwrap_or_else(|| "USD".to_string());

    let plans: Vec<PlanPricing> = pricing
        .into_iter()
        .map(|(plan, amount, curr)| {
            let formatted = format_price(amount, &curr);
            PlanPricing {
                plan,
                amount,
                formatted,
            }
        })
        .collect();

    Ok(Json(PricingResponse {
        country,
        currency,
        plans,
    }))
}

/// POST /subscriptions - Create a new subscription.
async fn create_subscription(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateSubscriptionRequest>,
) -> ApiResult<Json<CreateSubscriptionResponse>> {
    if req.plan != "standard" && req.plan != "premium" {
        return Err(ApiError::BadRequest(
            "Invalid plan. Must be 'standard' or 'premium'".into(),
        ));
    }

    if !state.config.has_razorpay() {
        return Err(ApiError::Internal("Payment provider not configured".into()));
    }

    let plan_id =
        std::env::var(format!("RAZORPAY_PLAN_{}", req.plan.to_uppercase())).map_err(|_| {
            ApiError::Internal(format!("Razorpay plan ID not configured for {}", req.plan))
        })?;

    let razorpay = RazorpayClient::new(
        state.config.razorpay_key_id.clone().unwrap(),
        state.config.razorpay_key_secret.clone().unwrap(),
    );

    // Use email from JWT claims (GoTrue provides this)
    let user_email = user
        .email
        .clone()
        .unwrap_or_else(|| "user@veracity.life".to_string());
    let customer = razorpay
        .find_customer_by_email(&user_email)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let customer_id = match customer {
        Some(c) => c.id,
        None => {
            let new_customer = razorpay
                .create_customer("Veracity User", &user_email)
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            new_customer.id
        }
    };

    let rz_sub = razorpay
        .create_subscription(&plan_id, Some(&customer_id), &user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let sub_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO subscriptions (id, user_id, plan, status, payment_provider, provider_subscription_id, created_at, updated_at)
        VALUES (?, ?, ?, 'pending', 'razorpay', ?, ?, ?)
        ON CONFLICT(user_id) DO UPDATE SET
            plan = excluded.plan,
            status = excluded.status,
            payment_provider = excluded.payment_provider,
            provider_subscription_id = excluded.provider_subscription_id,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(&sub_id)
    .bind(user.id.to_string())
    .bind(&req.plan)
    .bind(&rz_sub.id)
    .bind(&now)
    .bind(&now)
    .execute(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    let checkout_url = rz_sub
        .short_url
        .unwrap_or_else(|| format!("https://rzp.io/i/{}", rz_sub.id));

    Ok(Json(CreateSubscriptionResponse {
        subscription_id: rz_sub.id,
        checkout_url,
    }))
}

/// POST /subscriptions/cancel - Cancel subscription.
async fn cancel_subscription(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<serde_json::Value>> {
    let subscription = state
        .payment_db
        .get_subscription(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::NotFound("No active subscription".into()))?;

    if subscription.plan == "free" {
        return Err(ApiError::BadRequest("Cannot cancel free plan".into()));
    }

    let provider_sub_id = subscription
        .provider_subscription_id
        .ok_or_else(|| ApiError::Internal("No provider subscription ID".into()))?;

    if !state.config.has_razorpay() {
        return Err(ApiError::Internal("Payment provider not configured".into()));
    }

    let razorpay = RazorpayClient::new(
        state.config.razorpay_key_id.clone().unwrap(),
        state.config.razorpay_key_secret.clone().unwrap(),
    );

    razorpay
        .cancel_subscription(&provider_sub_id, true)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE subscriptions SET status = 'cancelled', updated_at = ? WHERE user_id = ?")
        .bind(&now)
        .bind(user.id.to_string())
        .execute(&state.payment_db.pool)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(serde_json::json!({
        "message": "Subscription will be cancelled at end of billing period"
    })))
}

/// POST /subscriptions/webhook/razorpay - Razorpay webhook handler.
async fn razorpay_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> ApiResult<Json<serde_json::Value>> {
    let webhook_secret = state
        .config
        .razorpay_webhook_secret
        .as_ref()
        .ok_or_else(|| ApiError::Internal("Webhook secret not configured".into()))?;

    let signature = headers
        .get("x-razorpay-signature")
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| ApiError::BadRequest("Missing signature header".into()))?;

    let razorpay = RazorpayClient::new(
        state.config.razorpay_key_id.clone().unwrap_or_default(),
        state.config.razorpay_key_secret.clone().unwrap_or_default(),
    );

    if !razorpay.verify_webhook_signature(&body, signature, webhook_secret) {
        tracing::warn!("Invalid Razorpay webhook signature");
        return Err(ApiError::Unauthorized("Invalid signature".into()));
    }

    let event = razorpay
        .parse_webhook_event(&body)
        .map_err(|e| ApiError::BadRequest(format!("Invalid webhook payload: {}", e)))?;

    tracing::info!(event = %event.event, "Received Razorpay webhook");

    match event.event.as_str() {
        "subscription.authenticated" | "subscription.activated" => {
            if let Some(sub) = event.payload.subscription {
                handle_subscription_activated(&state, &sub.entity).await?;
            }
        }
        "subscription.charged" => {
            if let Some(sub) = event.payload.subscription {
                handle_subscription_charged(&state, &sub.entity).await?;
            }
        }
        "subscription.cancelled" | "subscription.completed" | "subscription.expired" => {
            if let Some(sub) = event.payload.subscription {
                handle_subscription_ended(&state, &sub.entity).await?;
            }
        }
        "subscription.halted" | "subscription.pending" => {
            if let Some(sub) = event.payload.subscription {
                handle_subscription_halted(&state, &sub.entity).await?;
            }
        }
        _ => {
            tracing::debug!(event = %event.event, "Ignoring unhandled webhook event");
        }
    }

    Ok(Json(serde_json::json!({ "received": true })))
}

async fn handle_subscription_activated(
    state: &AppState,
    sub: &crate::services::razorpay::RazorpaySubscription,
) -> ApiResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let current_end = sub.current_end.map(|ts| {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_default()
    });

    sqlx::query(
        r#"
        UPDATE subscriptions
        SET status = 'active', current_period_end = ?, updated_at = ?
        WHERE provider_subscription_id = ?
        "#,
    )
    .bind(&current_end)
    .bind(&now)
    .bind(&sub.id)
    .execute(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    tracing::info!(subscription_id = %sub.id, "Subscription activated");
    Ok(())
}

async fn handle_subscription_charged(
    state: &AppState,
    sub: &crate::services::razorpay::RazorpaySubscription,
) -> ApiResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let current_start = sub.current_start.map(|ts| {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_default()
    });
    let current_end = sub.current_end.map(|ts| {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|dt| dt.to_rfc3339())
            .unwrap_or_default()
    });

    sqlx::query(
        r#"
        UPDATE subscriptions
        SET status = 'active', current_period_start = ?, current_period_end = ?, updated_at = ?
        WHERE provider_subscription_id = ?
        "#,
    )
    .bind(&current_start)
    .bind(&current_end)
    .bind(&now)
    .bind(&sub.id)
    .execute(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    tracing::info!(subscription_id = %sub.id, "Subscription charged");
    Ok(())
}

async fn handle_subscription_ended(
    state: &AppState,
    sub: &crate::services::razorpay::RazorpaySubscription,
) -> ApiResult<()> {
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        UPDATE subscriptions
        SET plan = 'free', status = 'active', payment_provider = NULL,
            provider_subscription_id = NULL, current_period_start = NULL,
            current_period_end = NULL, updated_at = ?
        WHERE provider_subscription_id = ?
        "#,
    )
    .bind(&now)
    .bind(&sub.id)
    .execute(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    tracing::info!(subscription_id = %sub.id, "Subscription ended, downgraded to free");
    Ok(())
}

async fn handle_subscription_halted(
    state: &AppState,
    sub: &crate::services::razorpay::RazorpaySubscription,
) -> ApiResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let status = match sub.status {
        SubscriptionStatus::Halted => "halted",
        SubscriptionStatus::Pending => "pending",
        _ => "active",
    };

    sqlx::query(
        "UPDATE subscriptions SET status = ?, updated_at = ? WHERE provider_subscription_id = ?",
    )
    .bind(status)
    .bind(&now)
    .bind(&sub.id)
    .execute(&state.payment_db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    tracing::warn!(subscription_id = %sub.id, status = %status, "Subscription payment issue");
    Ok(())
}

fn format_price(amount: i32, currency: &str) -> String {
    match currency {
        "INR" => format!("₹{}/mo", amount / 100),
        "USD" => format!("${}.{:02}/mo", amount / 100, amount % 100),
        "EUR" => format!("€{}.{:02}/mo", amount / 100, amount % 100),
        "GBP" => format!("£{}.{:02}/mo", amount / 100, amount % 100),
        _ => format!("{} {}/mo", amount / 100, currency),
    }
}

/// Build subscription routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(get_subscription))
        .route("/pricing", get(get_pricing))
        .route("/", post(create_subscription))
        .route("/cancel", post(cancel_subscription))
        .route("/webhook/razorpay", post(razorpay_webhook))
}
