"""Spanish shortcut editor: presentation preference, not city or command data."""
from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        before = game.save()
        page.locator("#world").focus()
        page.keyboard.press("?")
        dialog = page.locator("#keys")
        expect(dialog).to_be_visible()
        expect(dialog.get_by_role("heading", name="Keys", exact=True)).to_be_visible()
        language = dialog.locator("#binding-language")
        expect(language).to_have_value("en")
        language.focus()
        expect(language).to_be_focused()
        language.press("End")
        expect(language).to_have_value("es")
        expect(language).to_be_focused()
        expect(dialog).to_have_attribute("lang", "es")
        expect(dialog.get_by_role("heading", name="Atajos de teclado")).to_be_visible()
        dialog.locator("summary").click()
        action = dialog.locator("#binding-action")
        key = dialog.locator("#binding-key")
        expect(action).to_have_accessible_name("Acción")
        expect(key).to_have_accessible_name("Atajo")
        action.select_option("road-local")
        expect(action.locator("option:checked")).to_have_text("Calle local")
        key.select_option("I")
        apply = dialog.get_by_role("button", name="Aplicar atajo")
        apply.press("Enter")
        expect(dialog.locator("#binding-result")).to_have_text("Otra acción ya usa ese atajo.")
        key.select_option("Shift+I")
        apply.press("Enter")
        expect(dialog.locator("#binding-result")).to_have_text("Atajo guardado.")
        expect(dialog.get_by_test_id("key-list")).to_contain_text("Calle local")
        assert page.evaluate("JSON.parse(localStorage.getItem('civic-foundry-keybindings-v1'))") == {"road-local": "Shift+I"}
        assert game.save() == before
        language.select_option("en")
        expect(action).to_have_accessible_name("Action")
        expect(key).to_have_accessible_name("Shortcut")
        expect(action).to_have_value("road-local")
        expect(key).to_have_value("Shift+I")
        expect(dialog.get_by_role("heading", name="Keys", exact=True)).to_be_visible()
        language.select_option("es")
        page.keyboard.press("Escape")
        page.locator("#world").focus()
        page.keyboard.press("Shift+i")
        assert game.state()["tool"] == "road-local"
        assert game.save() == before
        page.reload()
        page.locator('[data-do="play"]').click()
        page.locator("#world").focus()
        page.keyboard.press("?")
        expect(dialog).to_have_attribute("lang", "es")
        expect(language).to_have_value("es")
        if not action.is_visible():
            dialog.locator("summary").click()
        dialog.get_by_role("button", name="Restaurar todos los valores predeterminados").press("Enter")
        expect(dialog.locator("#binding-result")).to_have_text("Atajos predeterminados restaurados.")
        assert page.evaluate("localStorage.getItem('civic-foundry-keybindings-v1')") is None
        assert page.evaluate("localStorage.getItem('civic-foundry-tutorial-language')") is None
        page.evaluate("localStorage.setItem('civic-foundry-binding-language', 'unknown')")
        page.reload()
        page.locator('[data-do="play"]').click()
        page.locator("#world").focus()
        page.keyboard.press("?")
        expect(language).to_have_value("en")
        expect(dialog.get_by_role("heading", name="Keys", exact=True)).to_be_visible()
    print(f"MOD06_KEYS_LANGUAGE_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
