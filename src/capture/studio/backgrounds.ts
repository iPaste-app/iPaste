import type { Size } from "../geometry";

// Swatches, zoomed views and exports all use the same artwork in document space.
export const backdrops = [
  { id: "iris", zh: "晴岚", en: "Iris", colors: ["#76baff", "#9995ff", "#ffd4da"] },
  { id: "lagoon", zh: "浅湾", en: "Lagoon", colors: ["#efffd4", "#71e5cd", "#1185bd"] },
  { id: "peach", zh: "蜜桃", en: "Peach", colors: ["#ffbbbc", "#ffe3b3", "#fc899c"] },
  { id: "sunset", zh: "日落", en: "Sunset", colors: ["#9157ce", "#ff8e83", "#ffd98d"] },
  { id: "cobalt", zh: "钴蓝", en: "Cobalt", colors: ["#75d7ff", "#3563ff", "#10166b"] },
  { id: "aurora", zh: "极光", en: "Aurora", colors: ["#09173b", "#152659", "#59188b"] },
  { id: "ember", zh: "余烬", en: "Ember", colors: ["#331431", "#b5204f", "#ff913b"] },
  { id: "orchid", zh: "兰紫", en: "Orchid", colors: ["#50179f", "#b33fc9", "#ff8ca4"] },
  { id: "paper", zh: "点阵纸", en: "Dot paper", colors: ["#fffdf7", "#eee9de"] },
  { id: "blueprint", zh: "蓝图", en: "Blueprint", colors: ["#295baf", "#103370"] },
  { id: "contour", zh: "等高线", en: "Contour", colors: ["#134148", "#076765", "#083642"] },
  { id: "carbon", zh: "石墨", en: "Graphite", colors: ["#161923", "#383d4b", "#11141a"] },
] as const;

type Context = CanvasRenderingContext2D;
type Preset = typeof backdrops[number];

function ramp(gradient: CanvasGradient, colors: readonly string[]) {
  colors.forEach((color, i) => gradient.addColorStop(i / (colors.length - 1), color));
  return gradient;
}

// Normalized coordinates keep luminous washes and folded edges in view even
// when the user switches from a landscape canvas to a portrait one.
function landscape(ctx: Context, { id, colors }: Preset) {
  ctx.fillStyle = ramp(ctx.createLinearGradient(0, 0, id === "sunset" ? 0 : 1, 1), colors);
  ctx.fillRect(0, 0, 1, 1);
  function glow(x: number, y: number, radius: number, color: string) {
    ctx.fillStyle = ramp(ctx.createRadialGradient(x, y, 0, x, y, radius), [color, `${color.slice(0, 7)}00`]);
    ctx.fillRect(0, 0, 1, 1);
  }
  function fold(y: number, first: number, last: number, end: number, startColor: string, endColor: string) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.bezierCurveTo(.37, first, .62, last, 1, end);
    ctx.lineTo(1, 1);
    ctx.lineTo(0, 1);
    ctx.closePath();
    ctx.fillStyle = ramp(ctx.createLinearGradient(0, y, 1, end), [startColor, endColor]);
    ctx.fill();
  }
  switch (id) {
    case "iris":
      glow(.07, .04, .78, "#9af5ff");
      glow(.9, .26, .64, "#ffb1da");
      fold(.72, .98, -.13, .12, "#4835e49c", "#fffbfd80");
      fold(.95, .82, .21, .42, "#8fb9ff", "#f9cfff50");
      glow(.94, 1, .58, "#ffdfae");
      break;
    case "lagoon":
      glow(.96, .08, .72, "#d5ffec");
      fold(.45, .1, 1.1, .41, "#ffffffe0", "#0d90a7a8");
      fold(.77, .19, 1, .55, "#0ab8b8", "#80ffff44");
      break;
    case "peach":
      glow(.12, .96, .7, "#ff7769");
      glow(.85, .03, .72, "#ff91c1");
      glow(.92, .93, .49, "#fff1b1");
      break;
    case "sunset":
      glow(.76, .55, .57, "#fff7a5");
      fold(.64, .31, 1.16, .51, "#ee5e7a", "#ff985c");
      fold(.69, .92, .55, .69, "#68348d", "#df4c71");
      fold(.93, .7, 1.09, .72, "#9e428c", "#422865");
      break;
    case "cobalt":
      fold(.26, 1.17, -.18, .02, "#143be4", "#8cecff");
      fold(.4, 1.3, .1, .19, "#15259b", "#488bff");
      fold(.53, 1.58, .19, .31, "#071b78", "#266af7");
      break;
    case "aurora":
      glow(.02, .22, .72, "#04d3b4");
      glow(.42, .95, .65, "#3158ee");
      glow(.89, .79, .49, "#b744ff");
      fold(.12, -.1, 1.16, .65, "#77ffd050", "#542da700");
      break;
    case "ember":
      glow(.06, .72, .72, "#180f2e");
      fold(1, 1.28, .56, -.14, "#f64136", "#ffbf48");
      fold(1, 1.22, .72, .15, "#a50539", "#ff6127");
      break;
    case "orchid":
      glow(.98, 0, .78, "#ffa890");
      fold(.22, -.22, .85, .51, "#f599ff", "#c425b33b");
      fold(.5, .01, 1.1, .75, "#8323b3", "#ffd6fb85");
      glow(.02, .92, .5, "#4813a6");
      break;
  }
}

// Bound path counts independently of megapixels. Unlike a pre-rasterized tile,
// the grid stays sharp at full resolution and keeps square cells on any ratio.
function texture(ctx: Context, { width: w, height: h }: Size, id: Preset["id"]) {
  const unit = Math.max(8, Math.max(w, h) / 48);
  ctx.lineWidth = Math.max(.7, unit * .046);
  ctx.beginPath();
  if (id === "paper") {
    ctx.fillStyle = "#68583f47";
    for (let x = unit / 2; x < w; x += unit) for (let y = unit / 2; y < h; y += unit) {
      ctx.moveTo(x + unit * .068, y);
      ctx.arc(x, y, unit * .068, 0, 2 * Math.PI);
    }
    ctx.fill();
  } else if (id === "blueprint") {
    for (const step of [unit, unit * 4]) {
      ctx.beginPath();
      for (let x = 0; x <= w; x += step) { ctx.moveTo(x, 0); ctx.lineTo(x, h); }
      for (let y = 0; y <= h; y += step) { ctx.moveTo(0, y); ctx.lineTo(w, y); }
      ctx.strokeStyle = "#d7f8ff32";
      ctx.stroke();
    }
  } else if (id === "contour") {
    for (let i = -12; i < 64; i++) {
      const y = i * unit;
      ctx.moveTo(0, y + unit * 3 * Math.sin(i / 7));
      ctx.bezierCurveTo(w * .4, y - h * .5, w * .55, y + h * .48, w, y + unit * 6 * Math.cos(i / 10));
    }
    ctx.strokeStyle = "#aaffd470";
    ctx.stroke();
  } else if (id === "carbon") {
    for (let x = -h; x < w; x += unit / 2) { ctx.moveTo(x, h); ctx.lineTo(x + h, 0); }
    ctx.strokeStyle = "#cbd6ff1a";
    ctx.stroke();
  }
}

export function paintBackground(ctx: Context, size: Size, background: string) {
  if (background === "transparent") return;
  const { width, height } = size;
  const preset = backdrops.find(item => item.id === background);
  if (!preset) {
    ctx.fillStyle = background.includes(",")
      ? ramp(ctx.createLinearGradient(0, 0, width, height), background.split(",")) : background;
    ctx.fillRect(0, 0, width, height);
    return;
  }
  ctx.save();
  ctx.scale(width, height);
  landscape(ctx, preset);
  ctx.restore();
  texture(ctx, size, preset.id);
}
