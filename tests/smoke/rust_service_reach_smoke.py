"""Sample actual building service coverage without changing the city."""
import copy
import re

from playwright.sync_api import expect
from rust_game import open_game


ROW = re.compile(
    r"(?:All residents|Children|Youths|Adults|Seniors) \(([\d,]+) people\): "
    r"([\d,]+) none, ([\d,]+) partial, ([\d,]+) full, ([\d,]+) unknown\."
)


def rows(result):
    counts = [
        [int(number.replace(",", "")) for number in values]
        for values in ROW.findall(result.inner_text())
    ]
    assert len(counts) == 5, result.inner_text()
    for group in counts:
        assert group[0] == sum(group[1:]), group
    assert counts[0] == [sum(group[i] for group in counts[1:]) for i in range(5)]
    return counts


def main() -> None:
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            page = game.page
            game.call("setSpeed", 0)
            saved = game.save()
            fixture = copy.deepcopy(saved)
            occupied = {
                household["buildingId"]
                for household in fixture["residents"]["households"]
                if household.get("buildingId")
            }
            access = fixture["serviceCached"]["accessByBuilding"]
            measured = sorted(occupied.intersection(access))
            assert len(measured) >= 2
            # Use genuine occupied buildings; force distinct observations for
            # two of them so the audit cannot confuse zero and missing reach.
            zero, missing = measured[:2]
            access[zero]["healthcare"] = 0
            del access[missing]
            game.load(fixture)
            baseline = game.save()
            people = sum(len(household["people"])
                         for household in baseline["residents"]["households"])
            by_home = {
                home: sum(len(household["people"])
                          for household in baseline["residents"]["households"]
                          if household.get("buildingId") == home)
                for home in (zero, missing)
            }
            page.get_by_test_id("tab-city").click()
            result = page.get_by_test_id("service-reach-audit")
            sample = page.get_by_test_id("sample-service-reach")
            field = page.get_by_test_id("service-reach-department")
            expect(result).to_contain_text("No snapshot sampled yet.")
            field.select_option("3")
            sample.click()
            expect(result).to_contain_text(
                f"Service reach: healthcare at tick {baseline['clock']['tick']}."
            )
            expect(result).to_contain_text("not disability counts")
            counts = rows(result)
            assert counts[0][0] == people
            assert counts[0][1] >= by_home[zero]
            assert counts[0][4] >= by_home[missing]
            assert game.save() == baseline
            first = result.locator("button").first
            expect(first).to_be_visible()
            target = {axis: int(first.get_attribute(f"data-{axis}")) for axis in ("x", "y")}
            identity = first.get_attribute("data-reach-building")
            assert identity and identity.isdigit()
            first.click()
            assert game.state()["selected"] == target
            assert game.save() == baseline

            # Remove the real building without refreshing the sampled report.
            # A stale link must refuse; it cannot select another building at
            # that location, change the tool, or modify the city.
            game.use("bulldoze", (target["x"], target["y"]))
            after_removal = game.save()
            assert after_removal != baseline
            assert all(str(item.get("kernelId")) != identity
                       for item in after_removal["buildings"]["items"])
            if not first.is_visible():
                page.get_by_test_id("tab-city").click()
            assert first.get_attribute("data-reach-building") == identity
            before_stale = game.state()
            first.click()
            expect(page.locator("#notification")).to_contain_text(
                "That sampled building no longer exists. Sample again."
            )
            for key in ("tool", "selected"):
                assert game.state()[key] == before_stale[key]
            assert game.save() == after_removal

            game.load(baseline)
            expect(result).to_contain_text("No snapshot sampled yet.")
            if not sample.is_visible():
                page.get_by_test_id("tab-city").click()
            field.select_option("3")
            sample.click()
            assert rows(result) == counts
            field.select_option("4")
            sample.click()
            expect(result).to_contain_text("Service reach: education")
            assert rows(result)[0][0] == people
            assert game.save() == baseline
            print("SERVICE_REACH_PASS", width, height, people, counts[0])


if __name__ == "__main__":
    main()
