//! Controls for what the city asks of builders, from `DevelopmentPolicyPanel.ts`.

use prism_city::policy::Policy;

use crate::numbers::whole;

pub fn html(policy: &Policy) -> String {
    let state = policy.state();
    let chosen = |bonus: f64| {
        if state.density_bonus == bonus {
            " selected"
        } else {
            ""
        }
    };
    let (none, one) = (chosen(0.0), chosen(1.0));
    let percent = |share: f64| whole(share * 100.0);
    let affordable = percent(state.affordable_housing_share);
    let fee = percent(state.development_fee_rate);
    let permits = percent(state.permitting_cost_reduction);
    let floor = percent(state.redevelopment_affordable_floor);
    let relocation = percent(state.lower_income_relocation_protection);
    format!(
        r#"<div class="development-policy" data-testid="development-policy-controls">
      <div class="policy-heading">Housing / development policy</div>
      <label class="policy-select-row"><span>Density bonus</span><select data-policy="densityBonus" data-testid="policy-density-bonus">
        <option value="0"{none}>Off</option>
        <option value="1"{one}>+1 residential intensity tier</option>
      </select></label>
      <label class="tax-row policy-row"><span>Affordable housing</span><input data-policy="affordableHousingShare" data-testid="policy-affordable-share" type="number" min="0" max="30" step="1" value="{affordable}"><b>%</b></label>
      <label class="tax-row policy-row"><span>Development fee</span><input data-policy="developmentFeeRate" data-testid="policy-development-fee" type="number" min="0" max="20" step="1" value="{fee}"><b>%</b></label>
      <label class="tax-row policy-row"><span>Permitting incentive</span><input data-policy="permittingCostReduction" data-testid="policy-permitting-incentive" type="number" min="0" max="50" step="5" value="{permits}"><b>%</b></label>
      <label class="tax-row policy-row"><span>Redevelopment affordability floor</span><input data-policy="redevelopmentAffordableFloor" data-testid="policy-redevelopment-floor" type="number" min="75" max="100" step="1" value="{floor}"><b>%</b></label>
      <label class="tax-row policy-row"><span>Lower-income relocation protection</span><input data-policy="lowerIncomeRelocationProtection" data-testid="policy-lower-income-relocation" type="number" min="50" max="100" step="1" value="{relocation}"><b>%</b></label>
      <button data-action="apply-development-policy" data-testid="apply-development-policy">Apply policy</button>
      <p class="legend" data-policy-status>Policies affect underwriting, affordability, density, and lower-income redevelopment safeguards.</p>
    </div>"#
    )
}
