// The preview mirrors the live Rust camera without putting a WebView IPC round
// trip on each animation frame. All distances are fractions of the viewport.
import { clamp, type Point, type Transform } from "../geometry.ts";
import tune from "./motion.json" with { type: "json" };

function ease(value: number) {
  const t = clamp(value, 0, 1);
  return t * t * (3 - 2 * t);
}

class Spring {
  value: number;
  velocity = 0;

  constructor(value: number) { this.value = value; }

  advance(target: number, rate: number, dt: number) {
    if (dt <= 0) return;
    const offset = this.value - target;
    const slope = this.velocity + rate * offset;
    const decay = Math.exp(-rate * dt);
    this.value = target + (offset + slope * dt) * decay;
    this.velocity = (this.velocity - rate * slope * dt) * decay;
  }

  confine() {
    if (this.value < 0 || this.value > 1) {
      this.value = clamp(this.value, 0, 1);
      this.velocity = 0;
    }
  }
}

export class PointerMotion {
  private x: Spring;
  private y: Spring;
  private previous: Point;
  private displayed: Point;
  private speed = 0;

  constructor(start: Point) {
    this.x = new Spring(start.x);
    this.y = new Spring(start.y);
    this.previous = start;
    this.displayed = start;
  }

  // A browser can deliver one motion event per display refresh. Subdivide
  // the segment to approximate the recorder's 5 ms input sampling cadence.
  sample(target: Point, aspect: number, dt: number): Point {
    const steps = clamp(Math.ceil(dt / .005), 1, 24);
    const start = this.previous;
    const step = dt / steps;
    const length = (x: number, y: number) => Math.hypot(x, y * aspect);
    const speed = Math.min(3, length(target.x - start.x, target.y - start.y) / Math.max(dt, .001));
    let point = this.displayed;
    for (let i = 1; i <= steps; i++) {
      const x = start.x + (target.x - start.x) * i / steps;
      const y = start.y + (target.y - start.y) * i / steps;
      this.speed += (speed - this.speed) * (1 - Math.exp(-step / .025));
      const gap = length(x - this.x.value, y - this.y.value);
      const activity = ease(Math.max(this.speed / .85, gap / .012));
      const rate = tune.pointerSlow + activity * (tune.pointerFast - tune.pointerSlow);
      const follow = (axis: Spring, goal: number, shown: number) => {
        const delta = goal - axis.value;
        if (axis.velocity * delta < 0) axis.velocity = 0;
        axis.advance(goal, rate, step);
        const left = goal - axis.value;
        if (left * delta <= 0 || Math.abs(left) < .00005) {
          axis.velocity = 0;
          axis.value = goal;
        }
        return clamp(axis.value + axis.velocity * activity * .005, Math.min(shown, goal), Math.max(shown, goal));
      };
      point = { x: follow(this.x, x, point.x), y: follow(this.y, y, point.y) };
    }
    this.previous = target;
    this.displayed = length(point.x - target.x, point.y - target.y) < .0001 ? target : point;
    return this.displayed;
  }
}

const fullCrop = 1 - 1 / tune.scale;
const centre = (pivot: number) => .5 + (pivot - .5) * fullCrop;
const compose = (click: number) => clamp(.5 + (click - .5) * 1.8, 0, 1);

class PanAxis {
  pivot: Spring;
  private goal: number;
  private previous?: number;
  private speed = 0;

  constructor(click: number) {
    this.goal = compose(click);
    this.pivot = new Spring(this.goal);
    this.previous = click;
  }

  follow(p: number | undefined, clicked: boolean, crop: number, dt: number) {
    let moving = false;
    let urgency = 0;
    if (p !== undefined) {
      const delta = p - (this.previous ?? p);
      if (clicked || dt <= 0 || dt > .15 || Math.abs(delta) > .18) this.speed = 0;
      else {
        if (delta * this.speed < 0) this.speed = 0;
        this.speed += (delta / dt - this.speed) * (1 - Math.exp(-dt / .042));
      }
      const safe = tune.safeZone / tune.scale;
      const offset = clamp(p + clamp(this.speed * tune.lead, -.1, .1), 0, 1) - centre(this.goal);
      if (Math.abs(offset) > safe) {
        const old = this.goal;
        this.goal = clicked ? compose(p) : clamp(old + (offset - Math.sign(offset) * safe) / fullCrop, 0, 1);
        moving = Math.abs(this.goal - old) > .001 && Math.abs(this.speed) > .12;
      }
      urgency = ease((Math.abs(p - centre(this.pivot.value)) * tune.scale - tune.safeZone) / .23);
    } else this.speed = 0;
    this.previous = p;
    const start = this.pivot.value;
    const rate = tune.pan + (tune.edgePan - tune.pan) * urgency;
    this.pivot.advance(start + clamp(this.goal - start, -.42, .42), rate, dt);
    if (p !== undefined && crop > .001) {
      const rel = (p - .5 - (this.pivot.value - .5) * crop) / (1 - crop);
      const spill = Math.max(0, Math.abs(rel) - .38);
      const push = spill - .1 * (1 - Math.exp(-spill / .1));
      this.pivot.value += Math.sign(rel) * Math.min(push, 1.25 * dt) * (1 - crop) / crop;
    }
    this.pivot.confine();
    return moving;
  }
}

export class PreviewCamera {
  private x: PanAxis;
  private y: PanAxis;
  private lens = new Spring(0);
  private age = 0;
  private hold = tune.hold;

  constructor(at: Point) {
    this.x = new PanAxis(at.x);
    this.y = new PanAxis(at.y);
  }

  sample(dt: number, mouse?: Point, click?: Point): Transform | undefined {
    const held = clamp(this.hold - this.age, 0, dt);
    this.lens.advance(1, tune.pushIn, held);
    this.lens.advance(0, tune.pullBack, dt - held);
    this.lens.confine();
    this.age += dt;
    if (this.age > this.hold && this.lens.value < .0001) return;
    if (click) {
      this.age = 0;
      this.hold = tune.hold;
    }
    const scale = tune.scale ** this.lens.value;
    const crop = 1 - 1 / scale;
    const point = this.age <= this.hold ? click ?? mouse : undefined;
    const panX = this.x.follow(point?.x, !!click, crop, dt);
    const panY = this.y.follow(point?.y, !!click, crop, dt);
    if ((panX || panY) && this.age < this.hold) {
      this.hold = Math.min(tune.maxHold, Math.max(this.hold, this.age + .55));
    }
    return { x: (1 - scale) * this.x.pivot.value, y: (1 - scale) * this.y.pivot.value, scale };
  }
}
