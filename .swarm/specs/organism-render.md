# OrganismEngine Render Methods

## What to Build

Replace the stub render methods in `OrganismEngine.ts` (created by `organism-engine.md`) with full Canvas 2D rendering implementations.

## Context

The engine class already has all state, types, and the `_render()` orchestrator that calls these methods in order. This spec provides the body of each private render method. You are editing `crates/desktop/ui/src/lib/components/investigation/OrganismEngine.ts` — do NOT create a new file.

## Color Palette (dark theme)

| Token   | Hex       | Usage                        |
|---------|-----------|------------------------------|
| blue    | `#60a5fa` | Planned tendrils, seed glow  |
| yellow  | `#fbbf24` | Active tendrils              |
| green   | `#34d399` | Complete tendrils, pass      |
| red     | `#f87171` | Dead ends, fail              |
| muted   | `#64748b` | Labels, secondary text       |
| bg      | `#0f172a` | Canvas background            |
| bgInner | `#1e293b` | Seed fill                    |

## Render Methods to Replace

Find each stub method in `OrganismEngine.ts` and replace it with the implementation below. Each method is `private` on the `OrganismEngine` class.

---

### `_renderBackground()`

Clears canvas and draws a subtle radial gradient from bgInner at center to bg at edges. This gives a vignette effect that draws the eye to the seed.

```typescript
private _renderBackground(): void {
  const ctx = this.ctx;
  ctx.clearRect(0, 0, this.width, this.height);

  const grad = ctx.createRadialGradient(
    this.cx, this.cy, 0,
    this.cx, this.cy, this.scale * 0.6
  );
  grad.addColorStop(0, '#1e293b');
  grad.addColorStop(1, '#0f172a');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, this.width, this.height);
}
```

---

### `_renderSeed()`

Draws the glowing center node. Three layers:
1. Outer glow — radial gradient, breathes with `pulsePhase`
2. Confidence ring — partial arc showing investigation confidence
3. Inner circle — solid fill with brightness overlay

```typescript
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
  ctx.globalCompositeOperation = 'lighter';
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

  // Brightness overlay
  if (brightness > 0.05) {
    ctx.globalCompositeOperation = 'lighter';
    ctx.fillStyle = `rgba(96, 165, 250, ${brightness * 0.15})`;
    ctx.beginPath();
    ctx.arc(this.cx, this.cy, radius, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}
```

---

### `_renderTendril(t: TendrilData)`

Draws a single tendril as a bezier curve with organic waviness. The curve uses sin-offset control points to avoid straight lines. Active tendrils glow brighter and pulse.

**Architecture:**
- Base point: center (cx, cy)
- End point: cx + cos(angle) * length, cy + sin(angle) * length
- Two control points offset perpendicular to the line using sin(elapsed + waveSeed)
- Glow: drawn first as a wider, transparent stroke with `compositeOperation: 'lighter'`
- Tip glow: radial gradient at the end point

```typescript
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

  // Organic waviness — sin offset on control points
  const wave1 = Math.sin(this.elapsed * 1.5 + t.waveSeed) * 15 * t.growthProgress;
  const wave2 = Math.sin(this.elapsed * 1.2 + t.waveSeed + 2) * 12 * t.growthProgress;

  const cp1x = this.cx + cosA * length * 0.33 + perpX * wave1;
  const cp1y = this.cy + sinA * length * 0.33 + perpY * wave1;
  const cp2x = this.cx + cosA * length * 0.66 + perpX * wave2;
  const cp2y = this.cy + sinA * length * 0.66 + perpY * wave2;

  // Pulse width for active tendrils
  const pulseWidth = t.status === 'active'
    ? 2.5 + Math.sin(t.pulsePhase) * 1
    : 1.5;

  // Glow layer (wider, transparent)
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  ctx.strokeStyle = t.color;
  ctx.lineWidth = pulseWidth + 4;
  ctx.globalAlpha = t.status === 'active' ? 0.12 : 0.06;
  ctx.beginPath();
  ctx.moveTo(this.cx, this.cy);
  ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, endX, endY);
  ctx.stroke();
  ctx.restore();

  // Main stroke
  ctx.save();
  ctx.strokeStyle = t.color;
  ctx.lineWidth = pulseWidth;
  ctx.globalAlpha = t.status === 'dead_end' ? 0.3 : 0.8;
  if (t.status === 'planned') {
    ctx.setLineDash([6, 6]);
    ctx.globalAlpha = 0.4;
  }
  ctx.beginPath();
  ctx.moveTo(this.cx, this.cy);
  ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, endX, endY);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.restore();

  // Tip glow
  if (t.status === 'active' || t.status === 'complete') {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    const tipGrad = ctx.createRadialGradient(endX, endY, 0, endX, endY, 12);
    tipGrad.addColorStop(0, t.color.replace(')', ', 0.4)').replace('rgb', 'rgba'));
    tipGrad.addColorStop(1, 'rgba(0,0,0,0)');

    // Handle hex colors by converting
    const rgb = hexToRgb(t.color) ?? hexToRgb(STATUS_COLORS[t.status]) ?? { r: 96, g: 165, b: 250 };
    const tipGrad2 = ctx.createRadialGradient(endX, endY, 0, endX, endY, 12);
    tipGrad2.addColorStop(0, `rgba(${rgb.r},${rgb.g},${rgb.b},0.4)`);
    tipGrad2.addColorStop(1, `rgba(${rgb.r},${rgb.g},${rgb.b},0)`);

    ctx.fillStyle = tipGrad2;
    ctx.beginPath();
    ctx.arc(endX, endY, 12, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  // Tip dot
  ctx.save();
  ctx.fillStyle = t.color;
  ctx.globalAlpha = t.status === 'dead_end' ? 0.3 : 0.9;
  ctx.beginPath();
  ctx.arc(endX, endY, t.status === 'active' ? 5 : 4, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}
```

**IMPORTANT**: The `_renderTendril` method references the module-level `hexToRgb` function and `STATUS_COLORS` constant already defined in the engine file from `organism-engine.md`. No new imports or declarations needed.

---

### `_renderParticle(p: Particle)`

Draws a single particle as a glowing dot with a short motion trail. Uses `compositeOperation: 'lighter'` for additive blending.

```typescript
private _renderParticle(p: Particle): void {
  if (p.alpha < 0.01) return;
  const ctx = this.ctx;

  ctx.save();
  ctx.globalCompositeOperation = 'lighter';

  // Motion trail (line from previous position approximation)
  const trailLen = 6;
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

  // Glow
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

  // Domain label (non-additive so text is readable)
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
```

---

### `_renderCrossLinks()`

Draws faint curved connections between tendril tips. These appear during the analysis phase.

```typescript
private _renderCrossLinks(): void {
  if (this.crossLinks.length === 0) return;
  const ctx = this.ctx;

  ctx.save();
  ctx.globalCompositeOperation = 'lighter';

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

    // Curved midpoint (pulled toward center)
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
```

---

### `_renderScanLine()`

Draws a sweeping line during the critique phase. Rotates around center, leaving a fading arc trail.

```typescript
private _renderScanLine(): void {
  if (!this.scanLine.active) return;
  const ctx = this.ctx;
  const { angle, color } = this.scanLine;
  const sweepLen = TENDRIL_LENGTH * this.scale * 0.9;

  ctx.save();
  ctx.globalCompositeOperation = 'lighter';

  // Fading trail arc (covers last 30 degrees)
  const trailAngle = 0.5; // radians of trail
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
```

---

### `_renderText()`

Draws text labels on the canvas: query label at center, phase label below, LOI labels at tendril tips, and stats badges for completed tendrils.

```typescript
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
    ctx.letterSpacing = '0.08em';
    ctx.fillText(this.phaseLabel.toUpperCase(), this.cx, this.cy + this.seed.radius + 14);
    ctx.restore();
  }

  // LOI labels at tendril tips
  for (const t of this.tendrils.values()) {
    const length = TENDRIL_LENGTH * this.scale * t.growthProgress;
    if (length < 20) continue;

    const endX = this.cx + Math.cos(t.angle) * length;
    const endY = this.cy + Math.sin(t.angle) * length;

    // Label offset — push outward from tip
    const labelOffset = 18;
    const labelX = endX + Math.cos(t.angle) * labelOffset;
    const labelY = endY + Math.sin(t.angle) * labelOffset;

    ctx.save();
    ctx.fillStyle = '#94a3b8';
    ctx.font = '11px system-ui, -apple-system, sans-serif';
    ctx.globalAlpha = t.status === 'dead_end' ? 0.3 : 0.7;

    // Align text based on which side of center the label is
    if (Math.cos(t.angle) > 0.3) {
      ctx.textAlign = 'left';
    } else if (Math.cos(t.angle) < -0.3) {
      ctx.textAlign = 'right';
    } else {
      ctx.textAlign = 'center';
    }
    ctx.textBaseline = Math.sin(t.angle) > 0.3 ? 'top' : Math.sin(t.angle) < -0.3 ? 'bottom' : 'middle';

    ctx.fillText(t.label, labelX, labelY);

    // Stats badge for completed tendrils
    if (t.status === 'complete' && t.evidenceCount > 0) {
      ctx.fillStyle = '#64748b';
      ctx.font = '600 9px system-ui, -apple-system, sans-serif';
      const badgeY = Math.sin(t.angle) > 0 ? labelY + 14 : labelY - 14;
      ctx.fillText(`${t.evidenceCount}e ${t.claimCount}c`, labelX, badgeY);
    }

    ctx.restore();
  }
}
```

## How to Apply

1. Open `crates/desktop/ui/src/lib/components/investigation/OrganismEngine.ts`
2. Find each stub method (e.g., `private _renderBackground(): void {}`)
3. Replace it with the corresponding implementation above
4. The `hexToRgb` function and constants (`TENDRIL_LENGTH`, `COLORS`, `STATUS_COLORS`, `SEED_BASE_RADIUS`) are already defined in the file from `organism-engine.md`

## Verification

After replacing all stubs:
1. File should have zero TypeScript errors
2. `_render()` calls all 7 methods in order: background, crosslinks, tendrils, particles, seed, scanline, text
3. No new imports needed — everything uses Canvas 2D API and existing module-level utilities

## Notes for Implementer

- Always `ctx.save()` / `ctx.restore()` around composite operation changes
- `compositeOperation: 'lighter'` is used for all glows — this creates additive blending on the dark background
- The `hexToRgb()` function is already in the file (module-level). Do NOT redeclare it.
- `createConicGradient` in `_renderScanLine` requires Chrome 99+ / Firefox 112+ / Safari 16.2+ — this is fine for Tauri (WebKit).
- Text uses `system-ui` font stack — no custom fonts needed.
- `ctx.letterSpacing` may not be available in all Canvas implementations. If TypeScript complains, remove it from `_renderText` — the visual difference is negligible.
