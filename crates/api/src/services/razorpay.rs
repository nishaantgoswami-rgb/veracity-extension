//! Razorpay payment integration.
//!
//! Razorpay Subscriptions API:
//! - Create a Plan (done once in dashboard or via API)
//! - Create a Subscription for a customer
//! - Handle webhooks for payment events

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Razorpay API base URL.
const RAZORPAY_API_URL: &str = "https://api.razorpay.com/v1";

/// Razorpay subscription status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Created,
    Authenticated,
    Active,
    Pending,
    Halted,
    Cancelled,
    Completed,
    Expired,
    #[serde(other)]
    Unknown,
}

/// Razorpay subscription response.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct RazorpaySubscription {
    pub id: String,
    pub plan_id: String,
    pub status: SubscriptionStatus,
    pub current_start: Option<i64>,
    pub current_end: Option<i64>,
    pub short_url: Option<String>,
    pub customer_id: Option<String>,
}

/// Razorpay customer response.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct RazorpayCustomer {
    pub id: String,
    pub email: Option<String>,
    pub name: Option<String>,
}

/// Request to create a Razorpay subscription.
#[derive(Debug, Serialize)]
pub struct CreateSubscriptionRequest {
    pub plan_id: String,
    pub total_count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_notify: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<serde_json::Value>,
}

/// Request to create a Razorpay customer.
#[derive(Debug, Serialize)]
pub struct CreateCustomerRequest {
    pub name: String,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<serde_json::Value>,
}

/// Razorpay webhook event.
#[derive(Debug, Deserialize)]
pub struct WebhookEvent {
    pub event: String,
    pub payload: WebhookPayload,
}

/// Razorpay webhook payload.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct WebhookPayload {
    pub subscription: Option<WebhookSubscription>,
    pub payment: Option<WebhookPayment>,
}

/// Subscription entity in webhook.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct WebhookSubscription {
    pub entity: RazorpaySubscription,
}

/// Payment entity in webhook.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct WebhookPayment {
    pub entity: WebhookPaymentEntity,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct WebhookPaymentEntity {
    pub id: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub email: Option<String>,
}

/// Razorpay API client.
pub struct RazorpayClient {
    http: reqwest::Client,
    key_id: String,
    key_secret: String,
}

impl RazorpayClient {
    /// Create a new Razorpay client.
    pub fn new(key_id: String, key_secret: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            key_id,
            key_secret,
        }
    }

    /// Create a customer in Razorpay.
    pub async fn create_customer(&self, name: &str, email: &str) -> Result<RazorpayCustomer> {
        let req = CreateCustomerRequest {
            name: name.to_string(),
            email: email.to_string(),
            notes: None,
        };

        let response = self
            .http
            .post(format!("{}/customers", RAZORPAY_API_URL))
            .basic_auth(&self.key_id, Some(&self.key_secret))
            .json(&req)
            .send()
            .await
            .context("Failed to create Razorpay customer")?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Razorpay customer creation failed: {}", error);
        }

        response
            .json()
            .await
            .context("Failed to parse Razorpay customer response")
    }

    /// Find customer by email.
    pub async fn find_customer_by_email(&self, email: &str) -> Result<Option<RazorpayCustomer>> {
        let response = self
            .http
            .get(format!("{}/customers", RAZORPAY_API_URL))
            .basic_auth(&self.key_id, Some(&self.key_secret))
            .send()
            .await
            .context("Failed to fetch Razorpay customers")?;

        if !response.status().is_success() {
            return Ok(None);
        }

        #[derive(Deserialize)]
        struct CustomerList {
            items: Vec<RazorpayCustomer>,
        }

        let list: CustomerList = response
            .json()
            .await
            .context("Failed to parse customer list")?;

        Ok(list
            .items
            .into_iter()
            .find(|c| c.email.as_deref() == Some(email)))
    }

    /// Create a subscription for a customer.
    pub async fn create_subscription(
        &self,
        plan_id: &str,
        customer_id: Option<&str>,
        user_id: &str,
    ) -> Result<RazorpaySubscription> {
        let req = CreateSubscriptionRequest {
            plan_id: plan_id.to_string(),
            total_count: 120, // ~10 years of monthly billing
            customer_id: customer_id.map(|s| s.to_string()),
            customer_notify: Some(1), // Razorpay sends payment links
            notes: Some(serde_json::json!({
                "user_id": user_id,
            })),
        };

        let response = self
            .http
            .post(format!("{}/subscriptions", RAZORPAY_API_URL))
            .basic_auth(&self.key_id, Some(&self.key_secret))
            .json(&req)
            .send()
            .await
            .context("Failed to create Razorpay subscription")?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Razorpay subscription creation failed: {}", error);
        }

        response
            .json()
            .await
            .context("Failed to parse Razorpay subscription response")
    }

    /// Get subscription by ID.
    #[allow(dead_code)]
    pub async fn get_subscription(&self, subscription_id: &str) -> Result<RazorpaySubscription> {
        let response = self
            .http
            .get(format!(
                "{}/subscriptions/{}",
                RAZORPAY_API_URL, subscription_id
            ))
            .basic_auth(&self.key_id, Some(&self.key_secret))
            .send()
            .await
            .context("Failed to fetch Razorpay subscription")?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to fetch subscription: {}", error);
        }

        response
            .json()
            .await
            .context("Failed to parse subscription response")
    }

    /// Cancel a subscription.
    pub async fn cancel_subscription(
        &self,
        subscription_id: &str,
        cancel_at_cycle_end: bool,
    ) -> Result<RazorpaySubscription> {
        let response = self
            .http
            .post(format!(
                "{}/subscriptions/{}/cancel",
                RAZORPAY_API_URL, subscription_id
            ))
            .basic_auth(&self.key_id, Some(&self.key_secret))
            .json(&serde_json::json!({
                "cancel_at_cycle_end": if cancel_at_cycle_end { 1 } else { 0 }
            }))
            .send()
            .await
            .context("Failed to cancel Razorpay subscription")?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to cancel subscription: {}", error);
        }

        response
            .json()
            .await
            .context("Failed to parse cancellation response")
    }

    /// Verify webhook signature.
    pub fn verify_webhook_signature(
        &self,
        body: &str,
        signature: &str,
        webhook_secret: &str,
    ) -> bool {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        type HmacSha256 = Hmac<Sha256>;

        let Ok(mut mac) = HmacSha256::new_from_slice(webhook_secret.as_bytes()) else {
            return false;
        };

        mac.update(body.as_bytes());

        // Signature is hex-encoded
        let Ok(expected) = hex::decode(signature) else {
            return false;
        };

        mac.verify_slice(&expected).is_ok()
    }

    /// Parse webhook event from body.
    pub fn parse_webhook_event(&self, body: &str) -> Result<WebhookEvent> {
        serde_json::from_str(body).context("Failed to parse webhook event")
    }
}

/// Map Razorpay plan IDs to our plan names.
/// These should match the plans created in Razorpay dashboard.
#[allow(dead_code)]
pub struct PlanMapping {
    pub standard_inr: String, // e.g., "plan_xxx" for INR Standard
    pub premium_inr: String,  // e.g., "plan_yyy" for INR Premium
    pub standard_usd: String, // e.g., "plan_zzz" for USD Standard
    pub premium_usd: String,  // e.g., "plan_www" for USD Premium
}

impl PlanMapping {
    /// Get plan ID for a given plan name and currency.
    #[allow(dead_code)]
    pub fn get_plan_id(&self, plan: &str, currency: &str) -> Option<&str> {
        match (plan, currency.to_uppercase().as_str()) {
            ("standard", "INR") => Some(&self.standard_inr),
            ("premium", "INR") => Some(&self.premium_inr),
            ("standard", "USD") => Some(&self.standard_usd),
            ("premium", "USD") => Some(&self.premium_usd),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subscription_status_deserialize() {
        let json = r#""active""#;
        let status: SubscriptionStatus = serde_json::from_str(json).unwrap();
        assert_eq!(status, SubscriptionStatus::Active);
    }

    #[test]
    fn test_webhook_event_deserialize() {
        let json = r#"{
            "event": "subscription.activated",
            "payload": {
                "subscription": {
                    "entity": {
                        "id": "sub_xxx",
                        "plan_id": "plan_yyy",
                        "status": "active"
                    }
                }
            }
        }"#;
        let event: WebhookEvent = serde_json::from_str(json).unwrap();
        assert_eq!(event.event, "subscription.activated");
    }
}
