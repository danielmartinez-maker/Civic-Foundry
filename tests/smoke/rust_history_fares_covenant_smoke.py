"""Restore real rent covenants and integrated fare policy together through history."""

from playwright.sync_api import expect

from rust_game import open_game
from rust_rental_covenant_smoke import rental


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        _, x, y, _ = rental(game)
        page = game.page
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")
        panel = page.get_by_role("region", name="Municipal rental covenant")
        apply = page.get_by_role("button", name="Apply rental covenant")
        covenant_status = panel.get_by_test_id("rental-covenant-status")
        policy = page.get_by_test_id("integrated-fares-toggle")
        sample = page.get_by_test_id("transit-fare-settlement")
        transit_tab = page.get_by_test_id("tab-transit")
        notice = "Run a new fare settlement check after restoring a checkpoint."

        def show_transit():
            if not policy.is_visible():
                transit_tab.click()
            expect(policy).to_be_visible()

        def inspect_rental():
            game.call("inspect", x, y)
            expect(panel).to_be_visible()

        def restore(label):
            history.click()
            expect(dialog).to_be_visible()
            dialog.get_by_role("button", name=label, exact=False).click()
            expect(dialog).to_be_hidden()

        def sample_now():
            show_transit()
            before = game.save()
            page.get_by_role("button", name="Check fare settlement", exact=True).click()
            expect(sample).to_contain_text(f"Tick {game.state()['tick']}.")
            assert game.save() == before, "sampling must not alter the city"
            return sample.inner_text()

        inspect_rental()
        base = game.save()
        assert not base.get("rentCovenants")
        assert "integratedFares" not in base["transit"]["network"]
        apply.click()
        expect(covenant_status).to_contain_text("Active")
        signed = game.save()
        assert len(signed["rentCovenants"]) == 1
        assert signed["treasury"] == base["treasury"]
        show_transit()
        expect(policy).to_have_attribute("aria-pressed", "false")
        policy.click()
        expect(policy).to_have_attribute("aria-pressed", "true")
        enabled = game.save()
        assert enabled["rentCovenants"] == signed["rentCovenants"]
        assert enabled["transit"]["network"]["integratedFares"] is True
        assert enabled["treasury"] == signed["treasury"]

        # A later real settlement snapshot becomes misleading after going back.
        game.step(1)
        worked = game.save()
        assert worked["rentCovenants"] == signed["rentCovenants"]
        sampled = sample_now()
        history.click()
        expect(dialog).to_be_visible()
        dialog.get_by_role("button", name="Close", exact=True).click()
        expect(dialog).to_be_hidden()
        expect(sample).to_have_text(sampled)
        assert game.save() == worked

        restore("Undo through Transfer fare policy")
        assert game.save() == signed
        show_transit()
        expect(policy).to_have_attribute("aria-pressed", "false")
        expect(sample).to_have_text(notice)
        restored_sample = sample_now()
        assert restored_sample != sampled
        inspect_rental()
        expect(covenant_status).to_contain_text("Active")

        restore("Undo through Municipal rental covenant")
        assert game.save() == base
        inspect_rental()
        expect(apply).to_be_visible()
        show_transit()
        expect(sample).to_have_text(notice)
        expect(policy).to_have_attribute("aria-pressed", "false")

        restore("Redo through Municipal rental covenant")
        assert game.save() == signed
        inspect_rental()
        expect(covenant_status).to_contain_text("Active")
        show_transit()
        expect(policy).to_have_attribute("aria-pressed", "false")
        sample_now()

        restore("Redo through Transfer fare policy")
        assert game.save() == worked, "redo lost the actual persisted rent/fare state or play"
        show_transit()
        expect(policy).to_have_attribute("aria-pressed", "true")
        expect(sample).to_have_text(notice)
        assert sample_now() == sampled
        inspect_rental()
        expect(covenant_status).to_contain_text("Active")

        game.load(worked)
        assert game.save() == worked
        inspect_rental()
        expect(covenant_status).to_contain_text("Active")
        show_transit()
        expect(policy).to_have_attribute("aria-pressed", "true")
        game.step(50)
        continued = game.save()
        game.load(worked)
        game.step(50)
        assert game.save() == continued, "the restored active policy/covenant did not replay"
        print(f"UX_MOB_REA_HISTORY_PASS {width}x{height}: covenant and fare policy, exact checkpoints and settlement snapshot", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
