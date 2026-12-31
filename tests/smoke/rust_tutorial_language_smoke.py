"""Run the bilingual First city tutorial in the packaged Rust game."""

from playwright.sync_api import expect
from rust_game import open_game


TITLES = [
    "Explora una manzana", "Reserva terreno para viviendas", "Suministra electricidad",
    "Abastece de agua a la ciudad", "Deja que crezca la ciudad", "Planea la siguiente manzana",
]


def check(width: int, height: int) -> None:
    with open_game(width, height, start=None) as game:
        page = game.page
        language = page.locator("#tutorial-language")
        expect(language).to_have_value("en")
        before = game.save()
        language.select_option("es")
        start = page.locator('#city-menu [data-do="tutorial"]')
        expect(start).to_have_text("Iniciar tutorial")
        assert before == game.save(), "language choice must not change the city"
        start.click()
        guide = page.get_by_role("region", name="Tutorial de tu primera ciudad")
        expect(guide).to_have_attribute("lang", "es")
        back = guide.get_by_role("button", name="Atrás", exact=True)
        expect(back).to_be_disabled()
        for index, title in enumerate(TITLES):
            expect(guide.locator("h2")).to_have_text(title)
            expect(guide.locator(".guide-label")).to_have_text(f"Primera ciudad · {index + 1} de 6")
            if index == 1:
                back.click()
                expect(guide.locator("h2")).to_have_text(TITLES[0])
                guide.get_by_role("button", name="Siguiente").click()
                guide.locator('[data-do="lesson"]').click()
                assert game.state()["tool"] == "zone-residential"
            guide.get_by_role("button", name="Finalizar" if index == 5 else "Siguiente").click()
        expect(guide).to_be_hidden()
        expect(page.locator("#world")).to_be_focused()
        page.reload()
        expect(language).to_have_value("es")
        start.click()
        page.locator('[data-do="menu"]').first.click()
        expect(start).to_have_text("Reiniciar tutorial")
        language.select_option("en")
        expect(start).to_have_text("Restart tutorial")
        start.click()
        english = page.get_by_role("region", name="First city tutorial")
        expect(english.locator("h2")).to_have_text("Explore a block")
        expect(english).to_have_attribute("lang", "en")
        english.get_by_role("button", name="End tutorial").click()
        page.evaluate("localStorage.setItem('civic-foundry-tutorial-language', 'unknown')")
        page.reload()
        expect(language).to_have_value("en")
        expect(start).to_have_text("Start tutorial")


if __name__ == "__main__":
    for viewport in [(1600, 1000), (1024, 650)]:
        check(*viewport)
    print("RUST_TUTORIAL_LANGUAGE_SMOKE_PASS")
