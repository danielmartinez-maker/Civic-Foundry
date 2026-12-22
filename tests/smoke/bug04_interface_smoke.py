"""Player-facing regressions for the BUG-04 and BUG-07 interface fixes."""
from __future__ import annotations

import os
from pathlib import Path
import traceback

from playwright.sync_api import sync_playwright

import isometric_pass_a_smoke as smoke
from isometric_pass_a_smoke import page_point

if os.environ.get('CIVIC_FOUNDRY_TEST_DIST'):
    smoke.DIST = Path(os.environ['CIVIC_FOUNDRY_TEST_DIST'])

def fixture(page):
    result = page.evaluate("""async () => {
      const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
      const { TerrainGrid } = await import('/src/world/terrain/TerrainGrid.js');
      const app = window.__civicApp;
      app.core = new SimulationCore({
        terrain: new TerrainGrid(28, 16, Array.from({length: 448}, () => ({
          elevation: .5, water: false, buildable: true, biome: 'grass'
        }))),
        seed: 108, startingFunds: 500000
      });
      const c = app.core;
      app.centerMap();
      c.clock.setSpeed(0);
      c.buildRoad(Array.from({length: 13}, (_, i) => ({x: 8 + i, y: 8})), 'local');
      c.paintZone([{x: 9, y: 7}, {x: 20, y: 7}], 'residential');
      c.step(1);
      return !!app.tools.parcelIdAt(c, 9, 7);
    }""")
    assert result, 'fixture parcel missing'
    frame(page)

def frame(page):
    page.evaluate('() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))')

def ui_state(page):
    return page.evaluate("""() => {
      const core = window.__civicApp.core;
      return [core.roads.list().length, core.zoning.list().length, core.treasury.balance];
    }""")

def check_layout(page):
    for size in [(1600, 1000), (1100, 700), (1024, 650)]:
        page.set_viewport_size(dict(zip(('width', 'height'), size)))
        boxes = page.locator('[data-tool]').evaluate_all("""tools => tools.map(t => {
          const b = t.getBoundingClientRect();
          const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
          return [t.dataset.tool, b.left, b.right, t.contains(hit)];
        })""")
        assert all(left >= 0 and right <= size[0] and hit for _, left, right, hit in boxes), (size, boxes)
        for tool in ['inspect', 'bulldoze']:
            button = page.get_by_test_id('tool-' + tool)
            button.click()
            assert button.get_attribute('aria-pressed') == 'true'
            button.press('Enter')
            assert button.evaluate('e => e.matches(":focus-visible")')
            assert page.locator('[data-tool-hint]').is_visible()

def check_budget(page):
    page.get_by_test_id('tab-budget').click()
    tax = page.locator('[data-tax=residential]')
    fire = page.get_by_test_id('budget-fire')
    fields = lambda: [tax.input_value(), fire.input_value()]
    tax.fill('11')
    tax.press('Tab')
    fire.fill('110')
    fire.press('Tab')
    assert fields() == ['11', '110'], fields()
    for field in (tax, fire):
        field.fill('')
        field.press('Tab')
    assert fields() == ['11', '110'], fields()
    for field in (tax, fire):
        field.fill('')
        field.press('-')
        assert field.evaluate('e => e.validity.badInput')
        field.press('Tab')
    assert fields() == ['11', '110'], fields()
    tax.fill('0')
    tax.press('Tab')
    assert fields() == ['0', '110'], fields()
    page.get_by_test_id('save').click()
    page.locator('#notification').get_by_text('City saved', exact=False).wait_for()
    tax.fill('12')
    tax.press('Tab')
    fire.fill('120')
    fire.press('Tab')
    page.get_by_test_id('load').click()
    page.wait_for_function("""() => window.__civicApp.core.taxes.getRate('residential') === 0 &&
      document.querySelector('[data-testid=budget-fire]').value === '110'""")
    assert fields() == ['0', '110']

def check_keyboard(page):
    fixture(page)
    page.evaluate("window.__civicApp.focusMapCell(12, 9)")
    frame(page)
    btn = page.get_by_test_id('tool-zone-residential')
    btn.focus()
    page.keyboard.press('Enter')
    before = ui_state(page)
    page.keyboard.press('Shift+ArrowRight')
    hint = page.locator('[data-tool-hint]')
    assert '2 to zone' in hint.inner_text(), hint.inner_text()
    page.keyboard.press('Escape')
    assert ui_state(page) == before
    assert '2 to zone' not in hint.inner_text()
    assert btn.evaluate('e => document.activeElement === e')
    page.keyboard.press('Enter')
    page.keyboard.press('Shift+ArrowRight')
    page.keyboard.press('Enter')
    assert ui_state(page)[1] == before[1] + 2, ui_state(page)
    assert btn.evaluate('e => document.activeElement === e')

def check_road(page):
    fixture(page)
    page.get_by_test_id('tool-road-local').click()
    before = ui_state(page)
    start, end = page_point(page, 10, 10), page_point(page, 13, 10)
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(*end)
    assert page.evaluate('window.__civicApp.previewPath.length') == 4
    page.keyboard.press('Escape')
    assert page.evaluate('window.__civicApp.previewPath.length') == 0
    page.mouse.up()
    assert ui_state(page) == before
    # External loss of native pointer capture must also disarm the gesture.
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(*end)
    page.locator('#world').evaluate('canvas => canvas.releasePointerCapture(1)')
    page.mouse.move(end[0] + 1, end[1])
    frame(page)
    assert page.evaluate('window.__civicApp.previewPath.length') == 0
    page.mouse.up()
    assert ui_state(page) == before
    touch = page.context.new_cdp_session(page)
    touch.send('Input.dispatchTouchEvent', {'type': 'touchStart', 'touchPoints': [dict(zip(('x', 'y'), start))]})
    touch.send('Input.dispatchTouchEvent', {'type': 'touchMove', 'touchPoints': [dict(zip(('x', 'y'), end))]})
    frame(page)
    assert page.evaluate('window.__civicApp.previewPath.length') == 4
    touch.send('Input.dispatchTouchEvent', {'type': 'touchCancel', 'touchPoints': []})
    frame(page)
    assert page.evaluate('window.__civicApp.previewPath.length') == 0
    assert ui_state(page) == before
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(*end)
    page.mouse.up()
    after = ui_state(page)
    assert after[0] == before[0] + 4 and after[2] < before[2], (before, after)
    start, end = page_point(page, 10, 11), page_point(page, 13, 11)
    touch.send('Input.dispatchTouchEvent', {'type': 'touchStart', 'touchPoints': [dict(zip(('x', 'y'), start))]})
    touch.send('Input.dispatchTouchEvent', {'type': 'touchMove', 'touchPoints': [dict(zip(('x', 'y'), end))]})
    touch.send('Input.dispatchTouchEvent', {'type': 'touchEnd', 'touchPoints': []})
    frame(page)
    finished = ui_state(page)
    assert finished[0] == after[0] + 4 and finished[2] < after[2], (after, finished)
    page.get_by_test_id('tool-zone-residential').click()
    start, end = page_point(page, 10, 12), page_point(page, 12, 12)
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(*end)
    page.keyboard.press('Escape')
    page.mouse.up()
    assert ui_state(page) == finished


def check_cadastre(page):
    fixture(page)
    T = page.get_by_test_id
    layer = T('urban-fabric-overlay')
    inspect = page.locator('#inspector-content')
    form = inspect.get_by_role('form', name='Parcel journey estimate')
    cell_point = lambda: page_point(page, 9, 7)
    summary = inspect.locator('[data-parcel-inspection]')
    for width, height in [(1600, 1000), (1024, 650)]:
        page.set_viewport_size({'width': width, 'height': height})
        frame(page)
        page.mouse.click(*cell_point())
        for mode in ['none', 'cadastre', 'zoning-envelope', 'redevelopment', 'none']:
            layer.select_option(mode)
            assert form.count() == 1, (mode, inspect.inner_text())
            if mode != 'none':
                assert summary.is_visible() and 'Parcel parcel:9,7' in summary.inner_text()
            page.mouse.click(*cell_point())
            assert form.count() == 1, (mode, inspect.inner_text())
            assert summary.get_attribute('data-parcel-inspection') == 'parcel:9,7'
            assert summary.is_visible() == (mode != 'none')
            form.get_by_label('Destination X').fill('20')
            form.get_by_label('Destination Y').fill('7')
            form.get_by_role('button', name='Estimate journey').click()
            result = T('parcel-journey-result').inner_text()
            assert '110 m' in result, (mode, result)


def check_load(page):
    census = page.evaluate("""() => {
      const c = window.__civicApp.core;
      c.buildRoad(Array.from({length: 22}, (_, i) => ({x: 48 + i, y: 36})), 'local');
      const cells = (x, y, width, height) => Array.from({length: width * height}, (_, i) =>
        ({x: x + i % width, y: y + Math.floor(i / width)}));
      c.paintZone(cells(49, 32, 4, 3), 'residential');
      c.paintZone(cells(58, 34, 5, 2), 'commercial');
      c.placeUtility("power", 49, 35);
      c.placeUtility("water", 51, 35);
      c.placeServiceFacility("fire_station", 53, 37);
      c.step(650);
      return [c.neighborhoodSnapshot.citywideServiceQuality, c.clock.tick];
    }""")
    assert census[0] < .55, census
    page.get_by_test_id('save').click()
    page.locator('#notification').get_by_text('City saved', exact=False).wait_for()
    page.reload(wait_until='domcontentloaded', timeout=45000)
    page.get_by_test_id("start-city").click()
    page.wait_for_function('!!window.__civicApp')
    page.get_by_test_id('speed-0').click()
    page.evaluate("""() => {
      const el = document.querySelector('#notification');
      window.toastHistory = [];
      new MutationObserver(() => window.toastHistory.push([
        el.textContent, el.classList.contains('visible'), performance.now()
      ])).observe(el, {childList: true, attributes: true});
    }""")
    page.get_by_test_id('load').click()
    page.wait_for_function("window.toastHistory.some(([t,v]) => t.startsWith('City loaded') && v)")
    page.wait_for_function("window.toastHistory.some(([t,v]) => t.includes('Service quality') && v)", timeout=10000)
    events = page.evaluate('window.toastHistory')
    first = next(i for i, (t, v, _) in enumerate(events) if t.startswith('City loaded') and v)
    _, _, started = events[first]
    _, _, ended = next((t, v, at) for t, v, at in events[first+1:] if not t.startswith('City loaded') or not v)
    assert ended - started >= 2500, events
    assert page.evaluate('window.__civicApp.core.clock.tick') == census[1], census
    print(f'Load receipt visible for {ended - started:.0f} ms before the queued service alert', flush=True)


def check_offmap_release(page):
    fixture(page)
    page.set_viewport_size({'width': 1440, 'height': 900})
    page.get_by_test_id('tool-road-local').click()
    start = page_point(page, 13, 6)
    before = ui_state(page)
    assert page.evaluate('() => window.__civicApp.renderer.canvasToCell(200,150,window.__civicApp.core)') is None
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(200, 150, steps=4)
    page.mouse.up()
    assert ui_state(page) == before, (before, ui_state(page))
    assert page.evaluate('window.__civicApp.previewPath.length') == 0
    # An intentional single-cell click is still a valid purchase.
    page.mouse.click(*start)
    assert ui_state(page)[0] == before[0] + 1
    assert ui_state(page)[2] < before[2]


def check_category_disarms(page):
    fixture(page)
    page.get_by_test_id('tool-bulldoze').click()
    before = ui_state(page)
    zones = page.get_by_role('button', name='Zones', exact=True)
    zones.focus()
    zones.press('Enter')
    assert page.evaluate('window.__civicApp.tools.activeTool') == 'inspect'
    assert zones.get_attribute('aria-pressed') == 'true'
    page.mouse.click(*page_point(page, 14, 8))
    assert ui_state(page) == before
    page.get_by_test_id('tool-zone-residential').click()
    assert page.get_by_test_id('tool-zone-residential').get_attribute('aria-pressed') == 'true'
    page.get_by_role('button', name='All tools').click()
    page.get_by_test_id('tool-bulldoze').click()
    page.mouse.click(*page_point(page, 14, 8))
    assert ui_state(page)[0] == before[0] - 1


def check_policy_draft(page):
    page.get_by_test_id('tab-housing').click()
    share = page.locator('[data-policy="affordableHousingShare"]')
    share.fill('20')
    apply = page.get_by_test_id('apply-development-policy')
    apply.click()
    state = lambda: page.evaluate('window.__civicApp.core.developmentPolicySnapshot')
    before = state()
    fields = page.locator('[data-testid="development-policy-controls"] input')
    for field in fields.all():
        original = field.input_value()
        field.fill('')
        apply.click()
        assert state() == before, (field.get_attribute('data-policy'), before, state())
        assert 'required' in page.locator('[data-policy-status]').inner_text().lower()
        field.fill(original)
    share.fill('0')
    apply.click()
    assert state()['affordableHousingShare'] == 0


def check_signal_draft(page):
    fixture(page)
    page.evaluate("""() => {
      const c = window.__civicApp.core;
      c.buildRoad(Array.from({length:9},(_,i)=>({x:15,y:4+i})),'local');
      c.setIntersectionControl(15,8,'signal');
    }""")
    page.get_by_test_id('tool-inspect').click()
    page.mouse.click(*page_point(page, 15, 8))
    offset = page.get_by_test_id('signal-timing-phaseOffsetTicks')
    offset.fill('3')
    page.get_by_test_id('signal-timing-apply').click()
    timing = lambda: page.evaluate('window.__civicApp.core.signalTimingAt(15,8)')
    before = timing()
    offset.fill('')
    page.get_by_test_id('signal-timing-apply').click()
    assert timing() == before
    assert 'required' in page.locator('#notification').inner_text().lower()
    offset.fill('0')
    page.get_by_test_id('signal-timing-apply').click()
    assert timing()['phaseOffsetTicks'] == 0


def check_hud_release(page):
    page.set_viewport_size({'width': 1440, 'height': 900})
    for tool in ['road-local', 'zone-residential']:
        page.get_by_test_id('tool-' + tool).click()
        before = ui_state(page)
        assert page.evaluate('document.elementFromPoint(1267,241).id') == 'overlay'
        assert page.evaluate('window.__civicApp.renderer.canvasToCell(1267,241,window.__civicApp.core)') is not None
        page.mouse.move(1040, 241)
        page.mouse.down()
        page.mouse.move(1267, 241, steps=4)
        page.mouse.up()
        assert ui_state(page) == before, (tool, before, ui_state(page))
        assert page.evaluate('window.__civicApp.previewPath.length') == 0


def check_transit_draft(page):
    fixture(page)
    page.get_by_test_id('tool-transit-stop').click()
    page.mouse.click(*page_point(page, 12, 7))
    page.mouse.click(*page_point(page, 17, 7))
    page.get_by_test_id('tab-transit').click()
    page.get_by_test_id('create-transit-line').click()
    page.get_by_test_id('set-transit-route').click()
    headway = page.get_by_test_id('transit-headway')
    fare = page.get_by_test_id('transit-fare')
    fleet = page.get_by_test_id('transit-fleet')
    enabled = page.get_by_test_id('transit-enabled')
    headway.fill('181')
    fare.fill('3.25')
    fleet.fill('5')
    enabled.check()
    draft = lambda: [headway.input_value(), fare.input_value(), fleet.input_value(), enabled.is_checked()]
    before = draft()
    page.get_by_test_id('tool-transit-stop').click()
    page.mouse.click(*page_point(page, 13, 5))
    assert 'road access required' in page.locator('#notification').inner_text()
    assert draft() == before, (before, draft())
    page.get_by_test_id('apply-transit-config').click()
    line = page.evaluate('window.__civicApp.core.transit.listLines()[0]')
    assert line['headwayTicks'] == 181 and line['fare'] == 3.25


def main():
    test_cases = {
        '418': check_load, '420': check_layout, '445': check_budget,
        '447': check_keyboard, '449': check_road, '450': check_cadastre,
        '479': check_offmap_release, '480': check_category_disarms, '481': check_policy_draft,
        '482': check_signal_draft, '486': check_hud_release, '487': check_transit_draft,
    }
    failed = []
    with sync_playwright() as p:
        browser = p.chromium.launch(
            executable_path=os.environ.get('CIVIC_FOUNDRY_CHROMIUM'),
            args=['--no-sandbox', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
        )
        for issue, run in test_cases.items():
            if os.environ.get('CIVIC_FOUNDRY_UI_CASE') not in (None, issue):
                continue
            context = browser.new_context(viewport={'width':1600,'height':1000}, reduced_motion='reduce', has_touch=True)
            page = context.new_page()
            page.set_default_timeout(15000)
            errors = []
            page.on('pageerror', lambda e: errors.append(str(e)))
            try:
                page.route('http://civic.test/**', smoke.route_asset)
                page.goto('http://civic.test/', wait_until='domcontentloaded', timeout=45000)
                page.get_by_test_id("start-city").click()
                page.wait_for_function('!!window.__civicApp', timeout=20000)
                page.get_by_test_id('speed-0').click()
                run(page)
                assert not errors, errors
                print(f'PASS #{issue}', flush=True)
            except Exception:
                failed.append(issue)
                traceback.print_exc()
            finally:
                context.close()
        browser.close()
    if failed:
        raise SystemExit('Failed browser checks: ' + ', '.join(failed))

if __name__ == '__main__':
    main()
