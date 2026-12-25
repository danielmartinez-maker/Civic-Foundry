"""Measures whether people can read the texts of a page and reach its controls."""

from __future__ import annotations

# For each text on the page: how much it contrasts with what is behind it at least. Where the
# background is see-through, it takes the worse of black and white for what is behind that.
LOW_CONTRAST = """async ([least, leastLarge]) => {
  // Colors that just changed take a frame, even without motion.
  for (let at = 0; at < 2; at += 1) await new Promise(requestAnimationFrame);
  const colors = (text) => [...text.matchAll(/rgba?\\(([^)]+)\\)/g)].map((it) => {
    const [r, g, b, a = 1] = it[1].split(/[ ,/]+/).map(Number);
    return [r, g, b, a];
  });
  const over = ([r, g, b, a], under) => [r, g, b].map((it, at) => it * a + under[at] * (1 - a));
  const light = (color) => {
    const [r, g, b] = color.map((it) => {
      const part = it / 255;
      return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const contrast = (one, other) => {
    const [low, high] = [light(one), light(other)].sort((a, b) => a - b);
    return (high + 0.05) / (low + 0.05);
  };
  const behind = (element) => {
    if (!element) return [[0, 0, 0], [255, 255, 255]];
    const style = getComputedStyle(element);
    const plain = colors(style.backgroundColor)[0] ?? [0, 0, 0, 0];
    const drawn = style.backgroundImage.includes("gradient") ? colors(style.backgroundImage) : [];
    if (drawn.length && drawn.every((it) => it[3] === 1)) return drawn;
    let under = plain[3] === 1 ? [plain] : behind(element.parentElement).map((it) => over(plain, it));
    if (drawn.length) under = under.flatMap((it) => drawn.map((color) => over(color, it)));
    return under;
  };
  const found = new Map();
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const text = walker.currentNode.textContent.trim();
    const element = walker.currentNode.parentElement;
    if (!text || element.closest(".sr-only, option, script, style, :disabled")) continue;
    if (!element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
    const style = getComputedStyle(element);
    let color = colors(style.color)[0];
    let opacity = 1;
    for (let at = element; at; at = at.parentElement) opacity *= getComputedStyle(at).opacity;
    color = [...color.slice(0, 3), color[3] * opacity];
    const size = parseFloat(style.fontSize);
    const isLarge = size >= 24 || (size >= 18.66 && style.fontWeight >= 700);
    const worst = Math.min(...behind(element).map((it) => contrast(over(color, it), it)));
    if (worst >= (isLarge ? leastLarge : least)) continue;
    const name = `${element.tagName.toLowerCase()}.${element.className} in ${
      element.closest("[id], [data-testid]")?.id || element.closest("[data-testid]")?.dataset.testid}`;
    if (!found.has(name)) found.set(name, `${worst.toFixed(1)} ${name}: ${text.slice(0, 30)}`);
  }
  return [...found.values()];
}"""

# Controls that no scrolling brings to where a player can click them.
OUT_OF_REACH = """() => {
  const missing = [];
  for (const it of document.querySelectorAll("button, select, input, summary")) {
    if (!it.checkVisibility({ checkVisibilityCSS: true })) continue;
    it.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
    const box = it.getBoundingClientRect();
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const top = document.elementFromPoint(x, y);
    const isInside = box.left >= -1 && box.right <= innerWidth + 1 && box.top >= -1
      && box.bottom <= innerHeight + 1;
    if (isInside && (it.contains(top) || top?.closest("label")?.contains(it))) continue;
    const name = it.dataset.testid || it.id || it.dataset.action || it.textContent.trim();
    missing.push(`${name}, under ${top?.className || top?.tagName}`);
  }
  return missing;
}"""

# What covers the button that closes the open panel, wherever players scrolled to.
COVERS_CLOSE = """() => {
  const button = document.querySelector(".panel-close");
  const page = document.querySelector(".dock-page:not([hidden])");
  const box = button.getBoundingClientRect();
  const covers = new Set();
  for (let y = 0; y < page.scrollHeight; y += 8) {
    page.scrollTop = y;
    const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    if (!button.contains(top)) covers.add(`${top?.tagName} ${top?.textContent.slice(0, 30)}`);
  }
  page.scrollTop = 0;
  return [...covers];
}"""

PANELS = ("city", "transit", "economy", "housing", "budget", "news", "search")


def low_contrast(page, least: float, least_large: float) -> list[str]:
    return page.evaluate(LOW_CONTRAST, [least, least_large])


def covers_close(page) -> list[str]:
    return page.evaluate(COVERS_CLOSE)


def out_of_reach(page) -> list[str]:
    return page.evaluate(OUT_OF_REACH)
