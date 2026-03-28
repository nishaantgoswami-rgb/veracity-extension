# OrganismEngine -- Core TypeScript Canvas Engine

## What to Build

Create `crates/desktop/ui/src/lib/components/investigation/OrganismEngine.ts`

A pure TypeScript class that drives a Canvas 2D "living organism" visualization for investigation progress. The engine owns the rAF loop, physics, particle system, and exposes methods the Svelte wrapper calls to drive state transitions.

## Context

This replaces the static SVG `InvestigationMap.svelte`. The investigation is visualized as a living organism: a seed (center) grows tendrils (lines of inquiry), particles flow back (evidence), cross-links form (analysis), and the organism contracts and crystallizes (synthesis).

**Lifecycle phases the animation handles:**
- Phase 0 (Understanding): Seed appears, pulses while classifying
- Phase 1 (Planning): Tendrils grow outward from seed, one per LOI
- Phase 2 (Gathering): Active tendrils pulse, particles (evidence) flow back toward center
- Phase 3 (Analysis): Center brightens, cross-links appear between tendrils
- Phase 4 (Synthesis): Everything contracts inward, center grows
- Phase 5 (Critique): Quick scan line sweep, green/red pulse

## Dependencies

None. This is a standalone class with zero imports.

## File

```typescript
// ============================================================================
// OrganismEngine.ts -- Canvas 2D living investigation visualization
// Location: crates/desktop/ui/src/lib/components/investigation/OrganismEngine.ts
// ============================================================================

// -- Types --

export type TendrilStatus = 'planned' | 'active' | 'complete' | 'dead_end';

export type OrganismPhase =
  | 'idle'
  | 'understanding'
  | 'planning'
  | 'gathering'
  | 'analyzing'
  | 'synthesizing'
  | 'critiquing'
  | 'complete';

export interface TendrilData {
  id: string;
  label: string;           // LOI question text (truncated for display)
  status: TendrilStatus;
  angle: number;           // radians from center, assigned on creation
  growthProgress: number;  // 0..1 how far tendril has grown
  targetGrowth: number;    // target growthProgress (eased toward)
  pulsePhase: number;      // current pulse animation phase (radians)
  evidenceCount: number;
  claimCount: number;
  waveSeed: number;        // random offset for organic waviness
  color: string;           // current color (transitions on status change)
  targetColor: string;     // color we're easing toward
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  alpha: number;
  targetAlpha: number;
  color: string;
  radius: number;
  life: number;       // 0..1 remaining life
  decay: number;      // life lost per second
  tendrilId: string;  // which tendril spawned this
  domain?: string;    // source domain label (shown briefly)
  domainAlpha: number;
}

interface CrossLink {
  fromId: string;
  toId: string;
  alpha: number;
  targetAlpha: number;
  pulsePhase: number;
}

interface SeedState {
  radius: number;
  targetRadius: number;
  glowRadius: number;
  glowAlpha: number;
  pulsePhase: number;
  brightness: number;       // 0..1, increases during analysis
  targetBrightness: number;
}

interface ScanLine {
  angle: number;    // current sweep angle
  active: boolean;
  speed: number;    // radians per second
  color: string;    // green or red based on critique result
}

// -- Constants --

const COLORS = {
  blue:    '#60a5fa',
  yellow:  '#fbbf24',
  green:   '#34d399',
  red:     '#f87171',
  muted:   '#64748b',
  bg:      '#0f172a',
  bgInner: '#1e293b',
} as const;

const STATUS_COLORS: Record<TendrilStatus, string> = {
  planned:  COLORS.blue,
  active:   COLORS.yellow,
  complete: COLORS.green,
  dead_end: COLORS.red,
};

const MAX_PARTICLES = 50;
const TENDRIL_LENGTH = 0.38;        // fraction of min(width,height)
const SEED_BASE_RADIUS = 24;
const SEED_GLOW_RADIUS = 60;
const PARTICLE_SPAWN_INTERVAL = 0.3; // seconds between particle spawns per active tendril

// -- Easing --

function easeInOutCubic(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * Math.min(t, 1);
}

function lerpColor(from: string, to: string, t: number): string {
  const f = hexToRgb(from);
  const tgt = hexToRgb(to);
  if (!f || !tgt) return to;
  const r = Math.round(lerp(f.r, tgt.r, t));
  const g = Math.round(lerp(f.g, tgt.g, t));
  const b = Math.round(lerp(f.b, tgt.b, t));
  return `rgb(${r},${g},${b})`;
}

function hexToRgb(hex: string): { r: number; g: number; b: number } | null {
  const m = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(hex);
  return m ? { r: parseInt(m[1], 16), g: parseInt(m[2], 16), b: parseInt(m[3], 16) } : null;
}

// -- Engine --

export class OrganismEngine {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private dpr: number = 1;
  private width: number = 0;
  private height: number = 0;
  private cx: number = 0;    // center x
  private cy: number = 0;    // center y
  private scale: number = 1; // min(w,h) for proportional sizing

  // State
  private phase: OrganismPhase = 'idle';
  private seed: SeedState;
  private tendrils: Map<string, TendrilData> = new Map();
  private particles: Particle[] = [];
  private crossLinks: CrossLink[] = [];
  private scanLine: ScanLine = { angle: 0, active: false, speed: Math.PI * 2, color: COLORS.green };
  private queryLabel: string = '';
  private phaseLabel: string = '';
  private confidence: number = 0;
  private targetConfidence: number = 0;

  // Timing
  private rafId: number = 0;
  private lastTime: number = 0;
  private elapsed: number = 0;
  private particleTimer: number = 0;
  private running: boolean = false;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    const ctx = canvas.getContext('2d', { alpha: false });
    if (!ctx) throw new Error('Canvas 2D context unavailable');
    this.ctx = ctx;

    this.seed = {
      radius: 0,
      targetRadius: SEED_BASE_RADIUS,
      glowRadius: SEED_GLOW_RADIUS,
      glowAlpha: 0.3,
      pulsePhase: 0,
      brightness: 0,
      targetBrightness: 0,
    };

    this.resize();
  }

  // -- Lifecycle --

  start(): void {
    if (this.running) return;
    this.running = true;
    this.lastTime = performance.now();
    this.rafId = requestAnimationFrame(this._tick);
  }

  stop(): void {
    this.running = false;
    if (this.rafId) {
      cancelAnimationFrame(this.rafId);
      this.rafId = 0;
    }
  }

  resize(): void {
    this.dpr = window.devicePixelRatio || 1;
    const rect = this.canvas.getBoundingClientRect();
    this.width = rect.width;
    this.height = rect.height;
    this.canvas.width = rect.width * this.dpr;
    this.canvas.height = rect.height * this.dpr;
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    this.cx = this.width / 2;
    this.cy = this.height / 2;
    this.scale = Math.min(this.width, this.height);
  }

  destroy(): void {
    this.stop();
  }

  // -- Public API (called by Svelte wrapper) --

  /** Set the query text shown at center */
  setQuery(query: string): void {
    this.queryLabel = query.length > 22 ? query.slice(0, 20) + '...' : query;
  }

  /** Transition to a new phase */
  setPhase(phase: OrganismPhase): void {
    this.phase = phase;
    this.phaseLabel = phase.replace('_', ' ');

    switch (phase) {
      case 'understanding':
        this.seed.targetRadius = SEED_BASE_RADIUS;
        this.seed.targetBrightness = 0.1;
        break;
      case 'planning':
        this.seed.targetBrightness = 0.2;
        break;
      case 'gathering':
        this.seed.targetBrightness = 0.3;
        break;
      case 'analyzing':
        this.seed.targetBrightness = 0.6;
        this._buildCrossLinks();
        break;
      case 'synthesizing':
        this.seed.targetRadius = SEED_BASE_RADIUS * 1.8;
        this.seed.targetBrightness = 0.9;
        // Contract tendrils
        for (const t of this.tendrils.values()) {
          t.targetGrowth = 0.3;
        }
        break;
      case 'critiquing':
        this.scanLine.active = true;
        this.scanLine.angle = 0;
        break;
      case 'complete':
        this.scanLine.active = false;
        this.seed.targetBrightness = 0.5;
        break;
    }
  }

  /** Set confidence (0..1) -- drives glow intensity */
  setConfidence(value: number): void {
    this.targetConfidence = Math.max(0, Math.min(1, value));
  }

  /** Add a new tendril (line of inquiry) */
  addTendril(id: string, label: string, priority: number): void {
    if (this.tendrils.has(id)) return;
    // Redistribute angles evenly
    const count = this.tendrils.size + 1;
    let i = 0;
    for (const t of this.tendrils.values()) {
      t.angle = (2 * Math.PI * i) / count - Math.PI / 2;
      i++;
    }

    this.tendrils.set(id, {
      id,
      label: label.length > 35 ? label.slice(0, 33) + '...' : label,
      status: 'planned',
      angle: (2 * Math.PI * i) / count - Math.PI / 2,
      growthProgress: 0,
      targetGrowth: 1,
      pulsePhase: Math.random() * Math.PI * 2,
      evidenceCount: 0,
      claimCount: 0,
      waveSeed: Math.random() * 1000,
      color: STATUS_COLORS.planned,
      targetColor: STATUS_COLORS.planned,
    });
  }

  /** Activate a tendril (start gathering) */
  activateTendril(id: string): void {
    const t = this.tendrils.get(id);
    if (t) {
      t.status = 'active';
      t.targetColor = STATUS_COLORS.active;
    }
  }

  /** Complete a tendril */
  completeTendril(id: string, evidenceCount: number, claimCount: number): void {
    const t = this.tendrils.get(id);
    if (t) {
      t.status = 'complete';
      t.targetColor = STATUS_COLORS.complete;
      t.evidenceCount = evidenceCount;
      t.claimCount = claimCount;
    }
  }

  /** Kill a tendril (dead end) */
  killTendril(id: string): void {
    const t = this.tendrils.get(id);
    if (t) {
      t.status = 'dead_end';
      t.targetColor = STATUS_COLORS.dead_end;
      t.targetGrowth = 0.4; // shrink back
    }
  }

  /** Spawn evidence particle flowing toward center from a tendril */
  addEvidence(tendrilId: string, domain?: string): void {
    const t = this.tendrils.get(tendrilId);
    if (!t || this.particles.length >= MAX_PARTICLES) return;
    this._spawnParticle(t, domain);
  }

  /** Set critique result (green = pass, red = fail) */
  setCritiqueResult(passed: boolean): void {
    this.scanLine.color = passed ? COLORS.green : COLORS.red;
  }

  // -- rAF Loop --

  private _tick = (now: number): void => {
    if (!this.running) return;
    const dt = Math.min((now - this.lastTime) / 1000, 0.1); // cap at 100ms
    this.lastTime = now;
    this.elapsed += dt;

    this._update(dt);
    this._render();

    this.rafId = requestAnimationFrame(this._tick);
  };

  // -- Physics Update --

  private _update(dt: number): void {
    const easeDt = Math.min(dt * 3, 1); // speed factor for easing

    // Seed pulsing
    this.seed.pulsePhase += dt * 2;
    this.seed.radius = lerp(this.seed.radius, this.seed.targetRadius, easeDt);
    this.seed.brightness = lerp(this.seed.brightness, this.seed.targetBrightness, easeDt * 0.5);
    this.seed.glowAlpha = 0.15 + 0.15 * Math.sin(this.seed.pulsePhase) + this.seed.brightness * 0.3;

    // Confidence
    this.confidence = lerp(this.confidence, this.targetConfidence, easeDt * 0.3);

    // Tendrils
    for (const t of this.tendrils.values()) {
      // Growth
      t.growthProgress = lerp(t.growthProgress, t.targetGrowth, easeDt * 0.4);

      // Pulse (active tendrils pulse faster)
      const pulseSpeed = t.status === 'active' ? 4 : 1.5;
      t.pulsePhase += dt * pulseSpeed;

      // Color transition
      t.color = lerpColor(t.color, t.targetColor, easeDt * 0.5);
    }

    // Auto-spawn particles for active tendrils during gathering
    if (this.phase === 'gathering') {
      this.particleTimer += dt;
      if (this.particleTimer >= PARTICLE_SPAWN_INTERVAL) {
        this.particleTimer = 0;
        for (const t of this.tendrils.values()) {
          if (t.status === 'active' && this.particles.length < MAX_PARTICLES) {
            this._spawnParticle(t);
          }
        }
      }
    }

    // Particles
    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.life -= p.decay * dt;
      if (p.life <= 0) {
        this.particles.splice(i, 1);
        continue;
      }

      // Move toward center with slight curve
      const dx = this.cx - p.x;
      const dy = this.cy - p.y;
      const dist = Math.sqrt(dx * dx + dy * dy);
      if (dist > 2) {
        const speed = 80 + 40 * (1 - p.life); // accelerate as life decreases
        p.vx = lerp(p.vx, (dx / dist) * speed, dt * 3);
        p.vy = lerp(p.vy, (dy / dist) * speed, dt * 3);
        // Perpendicular drift for organic feel
        p.vx += Math.sin(this.elapsed * 3 + p.life * 10) * 8 * dt;
        p.vy += Math.cos(this.elapsed * 3 + p.life * 10) * 8 * dt;
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;

      // Fade alpha
      p.alpha = lerp(p.alpha, p.life > 0.2 ? p.targetAlpha : 0, easeDt);
      p.domainAlpha = Math.max(0, p.domainAlpha - dt * 0.8);
    }

    // Cross-links
    for (const link of this.crossLinks) {
      link.pulsePhase += dt * 1.5;
      link.alpha = lerp(link.alpha, link.targetAlpha, easeDt * 0.3);
    }

    // Scan line (critique phase)
    if (this.scanLine.active) {
      this.scanLine.angle += this.scanLine.speed * dt;
      if (this.scanLine.angle >= Math.PI * 2) {
        this.scanLine.active = false;
      }
    }
  }

  // -- Particle Spawning --

  private _spawnParticle(tendril: TendrilData, domain?: string): void {
    const length = TENDRIL_LENGTH * this.scale * tendril.growthProgress;
    const tipX = this.cx + Math.cos(tendril.angle) * length;
    const tipY = this.cy + Math.sin(tendril.angle) * length;

    // Spawn near tendril tip with slight randomness
    const spread = 8;
    this.particles.push({
      x: tipX + (Math.random() - 0.5) * spread,
      y: tipY + (Math.random() - 0.5) * spread,
      vx: (Math.random() - 0.5) * 20,
      vy: (Math.random() - 0.5) * 20,
      alpha: 0,
      targetAlpha: 0.7 + Math.random() * 0.3,
      color: tendril.color,
      radius: 2 + Math.random() * 2,
      life: 1,
      decay: 0.25 + Math.random() * 0.15,
      tendrilId: tendril.id,
      domain,
      domainAlpha: domain ? 1 : 0,
    });
  }

  // -- Cross-Link Building --

  private _buildCrossLinks(): void {
    const ids = [...this.tendrils.keys()];
    this.crossLinks = [];
    // Connect tendrils that are complete or active
    for (let i = 0; i < ids.length; i++) {
      for (let j = i + 1; j < ids.length; j++) {
        const a = this.tendrils.get(ids[i])!;
        const b = this.tendrils.get(ids[j])!;
        if (
          (a.status === 'complete' || a.status === 'active') &&
          (b.status === 'complete' || b.status === 'active')
        ) {
          this.crossLinks.push({
            fromId: ids[i],
            toId: ids[j],
            alpha: 0,
            targetAlpha: 0.15 + Math.random() * 0.1,
            pulsePhase: Math.random() * Math.PI * 2,
          });
        }
      }
    }
  }

  // -- Render (delegates to private methods -- see organism-render.md) --

  private _render(): void {
    this._renderBackground();
    this._renderCrossLinks();
    for (const t of this.tendrils.values()) {
      this._renderTendril(t);
    }
    for (const p of this.particles) {
      this._renderParticle(p);
    }
    this._renderSeed();
    this._renderScanLine();
    this._renderText();
  }

  // -- Render method stubs -- IMPLEMENTED IN organism-render.md --
  // These are listed here so the class compiles. The render spec provides
  // the full implementations to paste in place of these stubs.

  private _renderBackground(): void {}
  private _renderSeed(): void {}
  private _renderTendril(_t: TendrilData): void {}
  private _renderParticle(_p: Particle): void {}
  private _renderCrossLinks(): void {}
  private _renderScanLine(): void {}
  private _renderText(): void {}
}
```

## Verification

After creating this file, confirm:
1. `import { OrganismEngine } from './OrganismEngine'` resolves from the investigation component directory
2. All types are exported: `OrganismPhase`, `TendrilStatus`, `TendrilData`
3. The class compiles with the stub render methods (they get replaced by organism-render.md implementations)

## Notes for Implementer

- Do NOT add any imports. This file is dependency-free.
- The render method stubs are placeholders. After implementing `organism-render.md`, replace them with the real implementations.
- The `_tick` method is an arrow function to preserve `this` binding in rAF.
- `dt` is capped at 100ms to prevent physics explosions on tab-unfocus.
- Color lerping uses RGB interpolation (good enough for these palette colors).
- The `easeInOutCubic` function is defined for use in render methods added later. It is intentionally present even though the stubs do not call it.
