//! `GET /rulesets/{key}/deals`.

use std::sync::Arc;

use actix_web::{get, web};
use rauction_domain::views::RulesetHouses;
use rauction_domain::{Deal, Faction, HouseId, deal_order};

use super::deals::{label_of, labels_of, ranked, total_of, window};
use super::rulesets::RULESET_KEY;
use crate::dto::{DealSettingsDto, RulesetDealDto};
use crate::error::{ApiError, ErrorEnvelope};
use crate::query::{Checked, RulesetDealsQuery, RulesetDealsRequest};
use crate::response::{SettingsResponse, envelope, meta};
use crate::state::AppState;

envelope!(
    /// Envelope of the ruleset's suggested buys: the rows, the paging block and the thresholds used.
    pub RulesetDealListBody, list RulesetDealDto, settings DealSettingsDto
);

/// Suggested buys of the three markets of a ruleset, merged and ranked, most profitable first.
///
/// Each suggestion is one of the market deals (see `/markets/{house_id}/deals` for what the
/// figures mean) with the `faction` and `house_id` of the house that has the cheap listings,
/// so the same item can appear once per faction. Thresholds work as for a market and default
/// to the server's `DEALS_*` settings; `faction` limits the list to one house. The `settings`
/// object next to `data` and `meta` has the five thresholds actually used (`applied`) and the
/// server `defaults`; the auction house cut is not part of it. Each house is scored
/// with its own auction house cut: `AH_CUT_NEUTRAL_BPS` for the neutral house, `AH_CUT_BPS` for
/// Alliance and Horde, so neutral profits are lower for the same prices and a listing must be
/// cheaper there to count as a discount; the reported `deposit` uses the house's own rate
/// (`AH_DEPOSIT_NEUTRAL_BPS` or `AH_DEPOSIT_BPS`). Sold figures
/// and profits are estimates. Each market's result comes from the per-market cache (until
/// the market's newest scan changes or 5 minutes pass). Early on the list is empty: it needs
/// days of history.
///
/// The optional filters of the market deals (`class`, `subclass`, `max_sold_per_day`,
/// `price_min`, `price_max`, `max_cost`) and `item_id` (only the deals of that item, every
/// variant, in every requested house) apply to every house before the merge, so `meta.total`
/// counts the filtered deals.
#[utoipa::path(
    get,
    path = "/api/v1/rulesets/{key}/deals",
    tag = "deals",
    params(("key" = String, Path, description = RULESET_KEY), RulesetDealsQuery),
    responses(
        (status = 200, description = "One page of suggested buys", body = RulesetDealListBody),
        (status = 400, description = "A parameter is malformed or out of range", body = ErrorEnvelope),
        (status = 404, description = "Unknown ruleset", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope),
        (status = 503, description = "The database cannot be reached or answered too slowly", body = ErrorEnvelope),
    )
)]
#[get("/rulesets/{key}/deals")]
pub async fn list_ruleset_deals(
    state: web::Data<AppState>,
    path: web::Path<String>,
    Checked(request): Checked<RulesetDealsQuery>,
) -> Result<SettingsResponse<RulesetDealDto, DealSettingsDto>, ApiError> {
    let key = path.into_inner();
    let houses = state.require_ruleset(&key).await?;
    let (alliance, horde, neutral) = tokio::try_join!(
        of_faction(&state, &houses, &request, Faction::Alliance),
        of_faction(&state, &houses, &request, Faction::Horde),
        of_faction(&state, &houses, &request, Faction::Neutral),
    )?;
    let mut merged: Vec<(Faction, HouseId, &Deal)> = Vec::new();
    for (faction, house, deals) in [&alliance, &horde, &neutral].into_iter().flatten() {
        merged.extend(deals.iter().map(|deal| (*faction, *house, deal)));
    }
    merged.sort_by(|a, b| deal_order(a.2, b.2).then_with(|| a.1.cmp(&b.1)));

    let page = request.deals.page;
    let shown = window(&merged, page.offset(), page.limit());
    let labels = labels_of(&state, shown.iter().map(|(_, _, deal)| deal.item_id)).await?;
    let rows = shown
        .iter()
        .map(|(faction, house, deal)| {
            RulesetDealDto::new(*faction, *house, deal, label_of(&labels, deal))
        })
        .collect();
    // The cut and the deposit rate differ per house but are not part of the settings, so any
    // faction's parameters give the same thresholds.
    let applied = request.deals.params(&state.deals, None)?;
    Ok(SettingsResponse {
        data: rows,
        meta: meta(page, total_of(&merged)),
        settings: DealSettingsDto::new(&applied, &state.deals),
    })
}

/// The ranked deals of `faction`'s house, scored with that faction's auction house cut;
/// nothing when the faction is filtered out or has no stored house.
async fn of_faction(
    state: &AppState,
    houses: &RulesetHouses,
    request: &RulesetDealsRequest,
    faction: Faction,
) -> Result<Option<(Faction, HouseId, Arc<Vec<Deal>>)>, ApiError> {
    let Some(house) = *houses.get(faction) else { return Ok(None) };
    if request.faction.is_some_and(|only| only != faction) {
        return Ok(None);
    }
    let params = request.deals.params(&state.deals, Some(faction))?;
    Ok(Some((faction, house, ranked(state, house, &params).await?)))
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(list_ruleset_deals);
}
