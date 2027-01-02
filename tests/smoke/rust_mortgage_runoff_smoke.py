"""REA-03: exact contractual mortgage payments sampled from the actual city loan book."""
from playwright.sync_api import expect

from rust_collateral_smoke import with_book, open_housing
from rust_game import open_game


def check(width, height):
    with open_game(width=width, height=height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        open_housing(page)
        sample = page.get_by_test_id("sample-mortgage-runoff")
        result = page.get_by_test_id("mortgage-runoff-result")
        sample.press("Enter")
        expect(result).to_contain_text("No outstanding residential mortgages")
        seeded = with_book(game.save())
        loans = seeded["mortgages"]["loans"]
        loans[0].update(rate=0, payment=10_000_000)
        loans[1].update(rate=120_000, payment=10_000, monthsPaid=359)
        loans[2].update(rate=60_000, payment=30_000)
        game.load(seeded)
        game.call("setSpeed", 0)
        open_housing(page)
        expect(result).to_contain_text("No snapshot sampled yet.")
        before = game.save()
        sample.press("Enter")
        expect(result).to_contain_text(f"Snapshot at tick {before['clock']['tick']}")
        expect(result).to_contain_text("No refinancing or early repayment")
        rows = result.locator('[data-runoff-band="total"] [data-runoff-month]')
        expect(rows).to_have_count(12)
        first = rows.first
        # $1,031,000 outstanding; zero-rate regular loan, a last-month balloon,
        # and a regular positive-rate loan. All are actual saved contract terms.
        for key, cents in {
            "opening": 103_100_000, "principal": 10_115_000,
            "interest": 16_000, "cash": 10_131_000,
            "closing": 92_985_000, "maturities": 1,
        }.items():
            expect(first).to_have_attribute(f"data-{key}", str(cents))
        for at in range(12):
            row = rows.nth(at)
            for field in ("opening", "principal", "interest", "cash", "closing", "maturities"):
                parts = [
                    int(result.locator(f'[data-runoff-band="{band}"] [data-runoff-month]').nth(at)
                        .get_attribute(f"data-{field}"))
                    for band in ("lower", "middle", "upper")
                ]
                assert int(row.get_attribute(f"data-{field}")) == sum(parts)
            opening = int(row.get_attribute("data-opening"))
            principal = int(row.get_attribute("data-principal"))
            closing = int(row.get_attribute("data-closing"))
            assert opening == principal + closing
        expect(rows.nth(9)).to_have_attribute("data-maturities", "1")
        expect(result).to_contain_text("$1,031,000.00")
        assert game.save() == before
        shown = result.inner_text()
        game.load(before)
        game.call("setSpeed", 0)
        open_housing(page)
        expect(result).to_contain_text("No snapshot sampled yet.")
        sample.press("Enter")
        assert result.inner_text() == shown
        assert game.save() == before
        print(f"REA03_RUNOFF_PASS {width}x{height}: 12 months, exact cents and pooled contract terms")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
