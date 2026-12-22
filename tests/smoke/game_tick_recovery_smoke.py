"""Recover a failed simulation tick by loading the last known-good city."""
import os

from playwright.sync_api import expect, sync_playwright

from isometric_pass_a_smoke import route_asset


def main():
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            headless=True,
            executable_path=os.environ.get('CIVIC_FOUNDRY_CHROMIUM'),
            args=['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
        )
        try:
            page = browser.new_page(viewport={'width': 1366, 'height': 900}, reduced_motion='reduce')
            errors = []
            page.on('pageerror', lambda error: errors.append(str(error)))
            page.route('http://civic.test/**', route_asset)
            page.goto('http://civic.test/', wait_until='domcontentloaded')
            page.get_by_test_id("start-city").click()
            page.wait_for_function('() => !!window.__civicApp')
            page.get_by_test_id('speed-0').click()
            page.get_by_test_id('save').click()
            notice = page.locator('#notification')
            expect(notice).to_contain_text('City saved')
            saved_tick = page.evaluate('window.__civicApp.core.clock.tick')
            page.evaluate("""() => {
              const app = window.__civicApp;
              app.core.kernel.invariants.register({
                id: 'qa-browser-fault',
                cadence: { every: 1 },
                check: () => { throw Error('QA injected simulation invariant'); },
              });
              const frame = app.frame.bind(app);
              window.__faultTest = {
                core: app.core, time: -1, duplicates: 0,
                saveSlots: JSON.stringify(Object.entries(localStorage).sort()),
              };
              app.frame = (time) => {
                if (window.__faultTest.time === time) window.__faultTest.duplicates++;
                window.__faultTest.time = time;
                frame(time);
              };
            }""")
            page.get_by_test_id('speed-1').click()
            page.wait_for_function('window.__civicApp.core.kernel.diagnosticSnapshot().faulted')
            expect(notice).to_contain_text('Simulation paused')
            expect(notice).to_have_attribute('data-kind', 'error')
            assert page.evaluate('window.__civicApp.core.clock.speed') == 0
            page.get_by_test_id('speed-1').click()
            assert page.evaluate('window.__civicApp.core.clock.speed') == 0
            page.get_by_test_id('save').click()
            expect(notice).to_contain_text('Load')
            assert page.evaluate(
                'JSON.stringify(Object.entries(localStorage).sort()) === window.__faultTest.saveSlots'
            ), 'Faulted Save changed a storage slot'
            for _ in range(2):
                page.evaluate("window.__faultTest.beforeLoad = window.__civicApp.core")
                page.get_by_test_id('load').click()
                page.wait_for_function('window.__civicApp.core !== window.__faultTest.beforeLoad')
                expect(notice).to_contain_text(f'at tick {saved_tick}')
                assert page.evaluate('window.__civicApp.core !== window.__faultTest.core')
                expect(page.locator('[data-hud="tick"]')).to_have_text(str(saved_tick))
                page.get_by_test_id('speed-1').click()
                page.wait_for_function('tick => window.__civicApp.core.clock.tick >= tick + 3', arg=saved_tick)
                assert page.evaluate('window.__faultTest.duplicates') == 0
            assert not errors, errors
        finally:
            browser.close()
    print('TICK_RECOVERY_SMOKE_PASS')


if __name__ == '__main__':
    main()
