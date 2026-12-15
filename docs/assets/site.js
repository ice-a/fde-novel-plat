const chapters = [
  [
    "故人西来",
    "城南的雨下到三更还没有停的意思。",
    "谢临安把油纸伞压得很低。",
    "「这回打算留几日？」",
  ],
  [
    "灯下黑",
    "满屋的浆糊味混着陈年纸张的霉气扑面而来。",
    "他挑亮灯芯，将画轴一点点展开。",
    "门缝里，露出半柄油纸伞。",
  ],
  [
    "夜访城南",
    "他数着门牌走过第七户，在挂着「裱糊」木牌的铺子前站定。",
    "屋里有人在磨墨。",
    "「进来吧。」",
  ],
];
const buttons = document.querySelectorAll(".chapters button");
function showChapter(index) {
  const [title, intro, bold, quote] = chapters[index];
  buttons.forEach((button, i) =>
    button.setAttribute("aria-pressed", String(i === index)),
  );
  document.querySelector("#chapter-title").textContent = title;
  document.querySelector("#source").textContent =
    `## ${title}\n\n${intro}\n\n**${bold}**\n\n> ${quote}`;
  const nodes = ["p", "strong", "blockquote"].map((tag, i) => {
    const node = document.createElement(tag);
    node.textContent = [intro, bold, quote][i];
    return node;
  });
  document.querySelector("#excerpt").replaceChildren(...nodes);
}
buttons.forEach((button, i) =>
  button.addEventListener("click", () => showChapter(i)),
);
showChapter(0);
for (const copy of document.querySelectorAll(".code button")) {
  const code = copy.parentElement.querySelector("code");
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      copy.textContent = "已复制";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      copy.textContent = "请手动复制";
    }
    setTimeout(() => (copy.textContent = "复制"), 2300);
  });
}
