// The text and marks are already in the page. Typesetting only: keep the
// signs next to their words as the line breaks change, without breaking a
// line in the original or measuring the English column as part of the text.
(() => {
  const reading = document.body.dataset.marks === "reading";
  const rows = [...document.querySelectorAll(".mark-anchor > .marks")].map((row) => {
    const anchor = row.parentElement;
    const next = anchor.nextSibling;
    const section = anchor.closest("section");
    const column = anchor.closest(".de") || section.querySelector(":scope > div");
    let target = anchor;
    if (next?.nodeType === Node.TEXT_NODE && next.length) {
      // The first word can wrap just after the empty inline anchor.
      target = document.createRange();
      target.setStart(next, 0);
      target.setEnd(next, 1);
    } else if (next?.nodeType === Node.ELEMENT_NODE) {
      target = next;
    }
    return { row, target, column, section, left: row.classList.contains("L") };
  });

  // Preserve scan scale for unusually wide tracings. Use free space next to
  // the page number first, then indent only the affected German column.
  function reserveSpace() {
    const room = new Map();
    const viewport = document.documentElement.clientWidth;
    for (const { row, column, section, left } of rows) {
      const box = row.getBoundingClientRect();
      let edge = left ? 3 : viewport - 3;
      if (left && getComputedStyle(section).display === "grid") {
        for (const label of section.querySelectorAll(":scope > .fac > :is(a, span)")) {
          edge = Math.max(edge, label.getBoundingClientRect().right + 3);
        }
      } else if (!left && column.nextElementSibling?.classList.contains("en")) {
        const en = column.nextElementSibling.getBoundingClientRect();
        if (en.left > column.getBoundingClientRect().right) edge = en.left - 4;
      }
      const prop = left ? "--mark-extra-left" : "--mark-extra-right";
      const before = parseFloat(column.style.getPropertyValue(prop)) || 0;
      const needed = Math.ceil((left ? edge - box.left : box.right - edge) + before - 0.05);
      if (needed <= 0 && !before) continue;
      if (!room.has(column)) room.set(column, new Map());
      const props = room.get(column);
      props.set(prop, Math.max(props.get(prop) || 0, needed));
    }
    for (const [col, props] of room) {
      for (const [name, px] of props) col.style.setProperty(name, px + "px");
    }
  }

  let pending = false;
  function align() {
    pending = false;
    if (!reading) reserveSpace();
    const halfLine = parseFloat(getComputedStyle(document.documentElement).fontSize);
    const space = new Map();
    let previous, ends, top, bottom;
    const offsets = rows.map(({ row, target, column, left }) => {
      if (column !== previous) {
        previous = column;
        ends = { left: -Infinity, right: -Infinity };
        top = column.getBoundingClientRect().top;
        bottom = column.lastElementChild.getBoundingClientRect().bottom;
        space.set(column, 0);
      }
      const line = target.getClientRects()[0] || target.getBoundingClientRect();
      const side = left ? "left" : "right";
      const first = row.firstElementChild.getBoundingClientRect().height;
      const y = Math.max(ends[side], line.top + line.height / 2 - Math.min(first / 2, halfLine));
      const end = y + row.getBoundingClientRect().height;
      ends[side] = end + (reading ? 0 : 1.5);
      // Borrow at most half the usual paragraph gap. Keep consecutive
      // remarks legible even when a short sentence carries a long stack.
      space.set(column, Math.max(space.get(column), Math.ceil(end - bottom - halfLine)));
      return y - top;
    });
    rows.forEach(({ row }, i) => { row.style.top = offsets[i] + "px"; });
    for (const [column, px] of space) {
      column.style.paddingBottom = px > 0 ? px + "px" : "";
    }
  }

  function refresh() {
    if (!pending) requestAnimationFrame(align);
    pending = true;
  }
  align();
  document.fonts.ready.then(refresh);
  addEventListener("load", refresh);
  addEventListener("resize", refresh);
  new ResizeObserver(refresh).observe(document.querySelector("main"));
})();
