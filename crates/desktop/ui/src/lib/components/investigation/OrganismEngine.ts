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
const TENDRIL_LENGTH = 0.38;         // fraction of min(width,height)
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
  private scale: number = 1; // min(width, height)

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
    const ctx = canvas.getContext('2d', { alpha: true });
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

  // -- Public API --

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
        for (const t of this.tendrils.values()) {
          t.targetGrowth = 0.3;
        }
        break;
      case 'critiquing':
        this.scanLine.active = true;
        this.scanLine.angle = 0;
        break;
      case 'complete':
        this.seed.targetRadius = SEED_BASE_RADIUS * 1.4;
        this.seed.targetBrightness = 0.5;
        this.targetConfidence = 1;
        break;
    }
  }

  /** Set investigation confidence (0..1), shown as ring on seed */
  setConfidence(value: number): void {
    this.targetConfidence = Math.max(0, Math.min(1, value));
  }

  /** Register lines of inquiry; preserves existing tendrils, redistributes angles */
  addTendrils(lois: Array<{ id: string; label: string }>): void {
    // Add only new tendrils, preserve existing ones (and their growth progress)
    for (const { id, label } of lois) {
      if (this.tendrils.has(id)) continue;
      this.tendrils.set(id, {
        id,
        label: label.length > 35 ? label.slice(0, 33) + '...' : label,
        status: 'planned',
        angle: 0, // reassigned below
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
    // Redistribute angles evenly across all tendrils
    const total = this.tendrils.size;
    let idx = 0;
    for (const t of this.tendrils.values()) {
      t.angle = (2 * Math.PI * idx) / total - Math.PI / 2;
      idx++;
    }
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
      t.targetGrowth = 0.4;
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
    const dt = Math.min((now - this.lastTime) / 1000, 0.1);
    this.lastTime = now;
    this.elapsed += dt;

    this._update(dt);
    this._render();

    this.rafId = requestAnimationFrame(this._tick);
  };

  // -- Physics Update --

  private _update(dt: number): void {
    const easeDt = Math.min(dt * 3, 1);

    // Seed pulsing
    this.seed.pulsePhase += dt * 2;
    this.seed.radius = lerp(this.seed.radius, this.seed.targetRadius, easeDt);
    this.seed.brightness = lerp(this.seed.brightness, this.seed.targetBrightness, easeDt * 0.5);
    this.seed.glowAlpha = 0.15 + 0.15 * Math.sin(this.seed.pulsePhase) + this.seed.brightness * 0.3;

    // Confidence
    this.confidence = lerp(this.confidence, this.targetConfidence, easeDt * 0.3);

    // Tendrils
    for (const t of this.tendrils.values()) {
      t.growthProgress = lerp(t.growthProgress, t.targetGrowth, easeDt * 0.4);
      const pulseSpeed = t.status === 'active' ? 4 : 1.5;
      t.pulsePhase += dt * pulseSpeed;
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

      const dx = this.cx - p.x;
      const dy = this.cy - p.y;
      const dist = Math.sqrt(dx * dx + dy * dy);
      if (dist > 2) {
        const speed = 80 + 40 * (1 - p.life);
        p.vx = lerp(p.vx, (dx / dist) * speed, dt * 3);
        p.vy = lerp(p.vy, (dy / dist) * speed, dt * 3);
        p.vx += Math.sin(this.elapsed * 3 + p.life * 10) * 8 * dt;
        p.vy += Math.cos(this.elapsed * 3 + p.life * 10) * 8 * dt;
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;

      p.alpha = lerp(p.alpha, p.life > 0.2 ? p.targetAlpha : 0, easeDt);
      p.domainAlpha = Math.max(0, p.domainAlpha - dt * 0.8);
    }

    // Cross-links
    for (const link of this.crossLinks) {
      link.pulsePhase += dt * 1.5;
      link.alpha = lerp(link.alpha, link.targetAlpha, easeDt * 0.3);
    }

    // Scan line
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

  // -- Render --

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

  // -- Render Methods --

  private _renderBackground(): void {
    const ctx = this.ctx;
    // Clear at pixel level, then restore DPR transform
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    ctx.restore();

    // Subtle radial glow at center
    const grad = ctx.createRadialGradient(
      this.cx, this.cy, 0,
      this.cx, this.cy, this.scale * 0.4
    );
    grad.addColorStop(0, 'rgba(96, 165, 250, 0.06)');
    grad.addColorStop(1, 'rgba(96, 165, 250, 0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, this.width, this.height);
  }

  private _renderSeed(): void {
    const ctx = this.ctx;
    const { radius, glowRadius, glowAlpha, pulsePhase, brightness } = this.seed;

    // 1. Outer glow (breathing)
    const breathe = 1 + 0.15 * Math.sin(pulsePhase);
    const currentGlowR = glowRadius * breathe;
    const glowGrad = ctx.createRadialGradient(
      this.cx, this.cy, radius * 0.5,
      this.cx, this.cy, currentGlowR
    );
    glowGrad.addColorStop(0, `rgba(96, 165, 250, ${glowAlpha})`);
    glowGrad.addColorStop(0.5, `rgba(96, 165, 250, ${glowAlpha * 0.3})`);
    glowGrad.addColorStop(1, 'rgba(96, 165, 250, 0)');

    ctx.save();
    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = glowGrad;
    ctx.beginPath();
    ctx.arc(this.cx, this.cy, currentGlowR, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    // 2. Confidence ring
    if (this.confidence > 0.01) {
      ctx.save();
      ctx.strokeStyle = `rgba(96, 165, 250, ${0.4 + this.confidence * 0.4})`;
      ctx.lineWidth = 3;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.arc(
        this.cx, this.cy,
        radius + 8,
        -Math.PI / 2,
        -Math.PI / 2 + Math.PI * 2 * this.confidence
      );
      ctx.stroke();
      ctx.restore();
    }

    // 3. Inner circle
    ctx.save();
    ctx.fillStyle = '#1e293b';
    ctx.strokeStyle = `rgba(96, 165, 250, ${0.5 + brightness * 0.5})`;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(this.cx, this.cy, radius, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    if (brightness > 0.05) {
      ctx.globalCompositeOperation = 'source-over';
      ctx.fillStyle = `rgba(96, 165, 250, ${brightness * 0.15})`;
      ctx.beginPath();
      ctx.arc(this.cx, this.cy, radius, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.restore();
  }

  private _renderTendril(t: TendrilData): void {
    const ctx = this.ctx;
    const length = TENDRIL_LENGTH * this.scale * t.growthProgress;
    if (length < 2) return;

    const cosA = Math.cos(t.angle);
    const sinA = Math.sin(t.angle);
    const endX = this.cx + cosA * length;
    const endY = this.cy + sinA * length;

    // Perpendicular direction for waviness
    const perpX = -sinA;
    const perpY = cosA;

    // Organic waviness via sin-offset control points
    const wave1 = Math.sin(this.elapsed * 1.5 + t.waveSeed) * 15 * t.growthProgress;
    const wave2 = Math.sin(this.elapsed * 1.2 + t.waveSeed + 2) * 12 * t.growthProgress;

    const cp1x = this.cx + cosA * length * 0.33 + perpX * wave1;
    const cp1y = this.cy + sinA * length * 0.33 + perpY * wave1;
    const cp2x = this.cx + cosA * length * 0.66 + perpX * wave2;
    const cp2y = this.cy + sinA * length * 0.66 + perpY * wave2;

    const pulseWidth = t.status === 'active'
      ? 2.5 + Math.sin(t.pulsePhase) * 1
      : 1.5;

    // Glow layer
    ctx.save();
    ctx.globalCompositeOperation = 'source-over';
    ctx.strokeStyle = t.color;
    ctx.lineWidth = pulseWidth + 4;
    ctx.globalAlpha = t.status === 'active' ? 0.12 : 0.06;
    ctx.beginPath();
    ctx.moveTo(this.cx, this.cy);
    ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, endX, endY);
    ctx.stroke();
    ctx.restore();

    // Core line
    ctx.save();
    ctx.strokeStyle = t.color;
    ctx.lineWidth = pulseWidth;
    ctx.globalAlpha = t.status === 'dead_end' ? 0.3 : 0.8;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(this.cx, this.cy);
    ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, endX, endY);
    ctx.stroke();
    ctx.restore();

    // Tip glow
    if (t.status !== 'dead_end') {
      const tipRadius = t.status === 'active' ? 10 + Math.sin(t.pulsePhase) * 3 : 6;
      const rgb = hexToRgb(t.color) ?? { r: 96, g: 165, b: 250 };
      const tipGrad = ctx.createRadialGradient(endX, endY, 0, endX, endY, tipRadius);
      tipGrad.addColorStop(0, `rgba(${rgb.r},${rgb.g},${rgb.b},0.6)`);
      tipGrad.addColorStop(1, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);

      ctx.save();
      ctx.globalCompositeOperation = 'source-over';
      ctx.fillStyle = tipGrad;
      ctx.beginPath();
      ctx.arc(endX, endY, tipRadius, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }

  private _renderParticle(p: Particle): void {
    if (p.alpha < 0.01) return;
    const ctx = this.ctx;

    ctx.save();
    ctx.globalCompositeOperation = 'source-over';

    // Motion trail
    const trailX = p.x - (p.vx * 0.03);
    const trailY = p.y - (p.vy * 0.03);
    ctx.strokeStyle = p.color;
    ctx.globalAlpha = p.alpha * 0.3;
    ctx.lineWidth = p.radius * 0.6;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(trailX, trailY);
    ctx.lineTo(p.x, p.y);
    ctx.stroke();

    // Glow halo
    const rgb = hexToRgb(p.color) ?? { r: 96, g: 165, b: 250 };
    const glowGrad = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.radius * 3);
    glowGrad.addColorStop(0, `rgba(${rgb.r},${rgb.g},${rgb.b},${p.alpha * 0.5})`);
    glowGrad.addColorStop(1, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);
    ctx.globalAlpha = 1;
    ctx.fillStyle = glowGrad;
    ctx.beginPath();
    ctx.arc(p.x, p.y, p.radius * 3, 0, Math.PI * 2);
    ctx.fill();

    // Core dot
    ctx.fillStyle = p.color;
    ctx.globalAlpha = p.alpha;
    ctx.beginPath();
    ctx.arc(p.x, p.y, p.radius, 0, Math.PI * 2);
    ctx.fill();

    ctx.restore();

    // Domain label (non-additive for readability)
    if (p.domain && p.domainAlpha > 0.05) {
      ctx.save();
      ctx.globalAlpha = p.domainAlpha * 0.7;
      ctx.fillStyle = '#94a3b8';
      ctx.font = '9px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(p.domain, p.x, p.y - p.radius - 4);
      ctx.restore();
    }
  }

  private _renderCrossLinks(): void {
    if (this.crossLinks.length === 0) return;
    const ctx = this.ctx;

    ctx.save();
    ctx.globalCompositeOperation = 'source-over';

    for (const link of this.crossLinks) {
      if (link.alpha < 0.01) continue;
      const from = this.tendrils.get(link.fromId);
      const to = this.tendrils.get(link.toId);
      if (!from || !to) continue;

      const fromLen = TENDRIL_LENGTH * this.scale * from.growthProgress;
      const toLen = TENDRIL_LENGTH * this.scale * to.growthProgress;
      const x1 = this.cx + Math.cos(from.angle) * fromLen * 0.7;
      const y1 = this.cy + Math.sin(from.angle) * fromLen * 0.7;
      const x2 = this.cx + Math.cos(to.angle) * toLen * 0.7;
      const y2 = this.cy + Math.sin(to.angle) * toLen * 0.7;

      // Curved midpoint pulled toward center
      const mx = (x1 + x2) / 2 * 0.7 + this.cx * 0.3;
      const my = (y1 + y2) / 2 * 0.7 + this.cy * 0.3;

      const pulse = 0.7 + 0.3 * Math.sin(link.pulsePhase);
      ctx.strokeStyle = `rgba(96, 165, 250, ${link.alpha * pulse})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.quadraticCurveTo(mx, my, x2, y2);
      ctx.stroke();
    }

    ctx.restore();
  }

  private _renderScanLine(): void {
    if (!this.scanLine.active) return;
    const ctx = this.ctx;
    const { angle, color } = this.scanLine;
    const sweepLen = TENDRIL_LENGTH * this.scale * 0.9;

    ctx.save();
    ctx.globalCompositeOperation = 'source-over';

    // Fading trail arc (last ~30 degrees)
    const trailAngle = 0.5;
    const trailGrad = ctx.createConicGradient(angle - trailAngle, this.cx, this.cy);
    const rgb = hexToRgb(color) ?? { r: 52, g: 211, b: 153 };
    trailGrad.addColorStop(0, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);
    trailGrad.addColorStop(trailAngle / (Math.PI * 2), `rgba(${rgb.r},${rgb.g},${rgb.b},0.08)`);
    trailGrad.addColorStop(trailAngle / (Math.PI * 2) + 0.001, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);
    trailGrad.addColorStop(1, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);
    ctx.fillStyle = trailGrad;
    ctx.beginPath();
    ctx.arc(this.cx, this.cy, sweepLen, 0, Math.PI * 2);
    ctx.fill();

    // Scan line
    const endX = this.cx + Math.cos(angle) * sweepLen;
    const endY = this.cy + Math.sin(angle) * sweepLen;
    ctx.strokeStyle = color;
    ctx.globalAlpha = 0.4;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(this.cx, this.cy);
    ctx.lineTo(endX, endY);
    ctx.stroke();

    ctx.restore();
  }

  private _renderText(): void {
    const ctx = this.ctx;

    // Query label (center)
    if (this.queryLabel) {
      ctx.save();
      ctx.fillStyle = '#e2e8f0';
      ctx.font = 'bold 13px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(this.queryLabel, this.cx, this.cy);
      ctx.restore();
    }

    // Phase label (below center)
    if (this.phaseLabel) {
      ctx.save();
      ctx.fillStyle = '#64748b';
      ctx.font = '500 10px system-ui, -apple-system, sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'top';
      ctx.fillText(this.phaseLabel.toUpperCase(), this.cx, this.cy + this.seed.radius + 14);
      ctx.restore();
    }

    // LOI labels at tendril tips
    for (const t of this.tendrils.values()) {
      const length = TENDRIL_LENGTH * this.scale * t.growthProgress;
      if (length < 20) continue;

      const endX = this.cx + Math.cos(t.angle) * length;
      const endY = this.cy + Math.sin(t.angle) * length;

      const labelOffset = 18;
      const labelX = endX + Math.cos(t.angle) * labelOffset;
      const labelY = endY + Math.sin(t.angle) * labelOffset;

      ctx.save();
      ctx.fillStyle = '#94a3b8';
      ctx.font = '11px system-ui, -apple-system, sans-serif';
      ctx.globalAlpha = t.status === 'dead_end' ? 0.3 : 0.7;

      if (Math.cos(t.angle) > 0.3) {
        ctx.textAlign = 'left';
      } else if (Math.cos(t.angle) < -0.3) {
        ctx.textAlign = 'right';
      } else {
        ctx.textAlign = 'center';
      }
      ctx.textBaseline = Math.sin(t.angle) > 0.3 ? 'top' : Math.sin(t.angle) < -0.3 ? 'bottom' : 'middle';

      ctx.fillText(t.label, labelX, labelY);

      if (t.status === 'complete' && t.evidenceCount > 0) {
        ctx.fillStyle = '#64748b';
        ctx.font = '600 9px system-ui, -apple-system, sans-serif';
        const badgeY = Math.sin(t.angle) > 0 ? labelY + 14 : labelY - 14;
        ctx.fillText(`${t.evidenceCount}e ${t.claimCount}c`, labelX, badgeY);
      }

      ctx.restore();
    }
  }
}
