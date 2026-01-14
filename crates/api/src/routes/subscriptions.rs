//! Subscription and payment routes.

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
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
    pub payment_provider: String, // "razorpay" or "paypal"
}

/// Country query parameter.
#[derive(Debug, Deserialize)]
pub struct CountryQuery {
    pub country: Option<String>,
}

/// GET /subscriptions/me - Get current user's subscription.
async fn get_subscription(State(state): State<AppState>) -> ApiResult<Json<SubscriptionResponse>> {
    // TODO: Extract user ID from JWT, fetch subscription
    Ok(Json(SubscriptionResponse {
        plan: "free".to_string(),
        status: "active".to_string(),
        current_period_end: None,
        cancel_at_period_end: false,
    }))
}

/// GET /subscriptions/pricing - Get pricing for a country.
async fn get_pricing(
    State(state): State<AppState>,
    Query(query): Query<CountryQuery>,
) -> ApiResult<Json<PricingResponse>> {
    let country = query.country.unwrap_or_else(|| "US".to_string());

    // TODO: Look up pricing from DB based on country
    // For now, return default US pricing
    Ok(Json(PricingResponse {
        country: country.clone(),
        currency: "USD".to_string(),
        plans: vec![
            PlanPricing {
                plan: "standard".to_string(),
                amount: 999,
                formatted: "$9.99/mo".to_string(),
            },
            PlanPricing {
                plan: "premium".to_string(),
                amount: 2499,
                formatted: "$24.99/mo".to_string(),
            },
        ],
    }))
}

/// POST /subscriptions - Create a new subscription.
async fn create_subscription(
    State(state): State<AppState>,
    Json(req): Json<CreateSubscriptionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Create subscription with payment provider
    // Return checkout URL or client token
    Err(ApiError::Internal(
        "Subscription creation not implemented".into(),
    ))
}

/// POST /subscriptions/cancel - Cancel subscription.
async fn cancel_subscription(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Cancel subscription with payment provider
    Err(ApiError::Internal(
        "Subscription cancellation not implemented".into(),
    ))
}

/// POST /subscriptions/webhook/razorpay - Razorpay webhook handler.
async fn razorpay_webhook(
    State(state): State<AppState>,
    body: String,
) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Verify signature, process webhook event
    tracing::info!("Received Razorpay webhook");
    Ok(Json(serde_json::json!({ "received": true })))
}

/// POST /subscriptions/webhook/paypal - PayPal webhook handler.
async fn paypal_webhook(
    State(state): State<AppState>,
    body: String,
) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Verify signature, process webhook event
    tracing::info!("Received PayPal webhook");
    Ok(Json(serde_json::json!({ "received": true })))
}

/// Build subscription routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(get_subscription))
        .route("/pricing", get(get_pricing))
        .route("/", post(create_subscription))
        .route("/cancel", post(cancel_subscription))
        .route("/webhook/razorpay", post(razorpay_webhook))
        .route("/webhook/paypal", post(paypal_webhook))
}
