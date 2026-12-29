use axum::{Json, Router, routing::get};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_scalar::{Scalar, Servable};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "SpendSense API", version = "0.1.0",
        description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer, dashboard and budget resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
    ),
    paths(crate::budget::settings,crate::budget::set_up,crate::budget::start_month,crate::budget::month_budget,crate::budget::outlook,crate::budget::purchase_preview,crate::budget::past_months,crate::budget::past_month,crate::budget::set_account_role,crate::budget::add_item,crate::budget::change_item,crate::budget::remove_item,crate::budget::carry_over,crate::budget::add_link,crate::budget::remove_link,crate::budget::linkable_transactions,crate::budget::transaction_links,crate::budget_template::list,crate::budget_template::add,crate::budget_template::change,crate::budget_template::remove,crate::reference_data::timezones,crate::credit_card::schedule_preview,crate::credit_card::payment_preview,crate::credit_card::summary,crate::credit_card::forecast,crate::credit_card::pay_statement,crate::credit_card::allocate_payment,crate::credit_card::payments,crate::credit_card::unallocated_payments,crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
    modifiers(&BearerSecurity),
    tags(
        (name = "Reference data", description = "Shared available options"),
        (name = "Budgets", description = "The current month: money available, planned, due on cards and projected to be left"),
        (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
        (name = "Transfers", description = "Atomic caller-owned money movements"),
        (name = "Dashboard", description = "Currency-separated balances and UTC period summaries"),
        (name = "Transactions", description = "Caller-owned income, expenses and adjustments"),
        (name = "Health", description = "Public process/database checks"),
        (name = "Profile", description = "Authenticated provisioning/completion"),
        (name = "Accounts", description = "Caller-owned financial accounts, currencies, exact balances and lifecycle")
    )
)]
struct ApiDoc;

struct BearerSecurity;
impl Modify for BearerSecurity {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer_auth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}

pub(crate) fn router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    let spec = ApiDoc::openapi();
    let json_spec = spec.clone();
    Router::new()
        .route(
            "/openapi.json",
            get(move || {
                let spec = json_spec.clone();
                async move { Json(spec) }
            }),
        )
        .merge(Scalar::with_url("/docs", spec))
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn export_openapi_without_database() {
        let spec = ApiDoc::openapi();
        assert!(spec.paths.paths.contains_key("/v1/timezones"));
        assert!(
            spec.paths
                .paths
                .contains_key("/v1/statements/{statementId}/payment-preview")
        );
        if let Some(path) = std::env::var_os("SPENDSENSE_OPENAPI_OUTPUT") {
            std::fs::write(path, spec.to_pretty_json().unwrap()).unwrap();
        }
    }
}
