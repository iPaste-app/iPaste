export type ColorFormat = "HEX" | "RGB" | "HSL";

export function formatColor(pixel: Uint8ClampedArray, format: ColorFormat) {
  const [red, green, blue] = pixel;
  if (format === "HEX") return `#${[red, green, blue].map(v => v.toString(16).padStart(2, "0")).join("")}`.toUpperCase();
  if (format === "RGB") return `rgb(${red}, ${green}, ${blue})`;
  const [r, g, b] = [red, green, blue].map(v => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  const diff = max - min;
  const lightness = (min + max) / 2;
  const saturation = diff ? diff / (1 - Math.abs(2 * lightness - 1)) : 0;
  const hue = !diff ? 0 : max === r ? (g - b) / diff : max === g ? (b - r) / diff + 2 : (r - g) / diff + 4;
  return `hsl(${Math.round(hue * 60 + 360) % 360}, ${Math.round(saturation * 100)}%, ${Math.round(lightness * 100)}%)`;
}
