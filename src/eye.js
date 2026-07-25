export const EyeState = {
  IDLE: 'idle',
  LISTENING: 'listening',
  THINKING: 'thinking',
  SPEAKING: 'speaking',
  HAPPY: 'happy',
  CONFUSED: 'confused',
  DISCONNECTED: 'disconnected',
};

const WARM_IRIS = [
  { offset: '0%', color: '#ffb347' },
  { offset: '40%', color: '#e8923a' },
  { offset: '100%', color: '#c06e2a' },
];

const COOL_IRIS = [
  { offset: '0%', color: '#64c8ff' },
  { offset: '60%', color: '#3a8fd4' },
  { offset: '100%', color: '#1a5276' },
];

class SingleEye {
  constructor(svg, prefix, irisColors) {
    this.svg = svg;
    this.prefix = prefix;
    this.irisColors = irisColors;
    this.state = EyeState.IDLE;

    this.pupilTarget = { x: 100, y: 100 };
    this.pupilCurrent = { x: 100, y: 100 };
    this.blinkProgress = 0;
    this.isBlinking = false;
    this.squintAmount = 0;
    this.glowIntensity = 0.2;

    this.bg = this.el('eye-bg');
    this.sclera = this.el('sclera');
    this.iris = this.el('iris');
    this.pupil = this.el('pupil');
    this.upperLid = this.el('upper-lid');
    this.lowerLid = this.el('lower-lid');
    this.highlight1 = this.el('highlight-1');
    this.highlight2 = this.el('highlight-2');
    this.highlight3 = this.el('highlight-3');
    this.blush = this.el('blush');

    this.applyIrisGradient();
    this.initAnimations();
  }

  el(name) {
    return this.svg.querySelector(`#${this.prefix}-${name}`);
  }

  applyIrisGradient() {
    const grad = this.svg.querySelector(`#${this.prefix}-iris-grad`);
    if (grad) {
      while (grad.firstChild) grad.removeChild(grad.firstChild);
      for (const stop of this.irisColors) {
        const el = document.createElementNS('http://www.w3.org/2000/svg', 'stop');
        el.setAttribute('offset', stop.offset);
        el.setAttribute('stop-color', stop.color);
        grad.appendChild(el);
      }
    }
  }

  initAnimations() {
    this.startBlinkCycle();
    this.startIdleAnimation();
  }

  setState(newState) {
    if (this.state === newState) return;
    this.state = newState;

    if (newState === EyeState.DISCONNECTED) {
      this.closeEye();
    } else {
      this.openEye();
    }

    if (newState === EyeState.HAPPY) {
      this.squintEye();
      setTimeout(() => this.setState(EyeState.IDLE), 1800);
    }
  }

  closeEye() {
    this.isBlinking = true;
    this.blinkProgress = 1;
  }

  openEye() {
    this.blinkProgress = 0;
    this.isBlinking = false;
  }

  squintEye() {
    this.squintAmount = 1;
    setTimeout(() => { this.squintAmount = 0; }, 1400);
  }

  blink() {
    if (this.isBlinking || this.squintAmount > 0) return;
    this.isBlinking = true;
    this.blinkProgress = 0;

    setTimeout(() => {
      this.isBlinking = false;
      this.blinkProgress = 0;
    }, 120);
  }

  startBlinkCycle() {
    setInterval(() => {
      if (this.state === EyeState.IDLE || this.state === EyeState.LISTENING) {
        this.blink();
      }
    }, 2500 + Math.random() * 2500);
  }

  startIdleAnimation() {
    setInterval(() => {
      if (this.state === EyeState.IDLE) {
        this.pupilTarget = {
          x: 100 + (Math.random() - 0.5) * 12,
          y: 100 + (Math.random() - 0.5) * 8,
        };
      }
    }, 1800);
  }

  setPupilTarget(x, y) {
    this.pupilTarget = { x, y };
  }

  update() {
    this.pupilCurrent.x += (this.pupilTarget.x - this.pupilCurrent.x) * 0.1;
    this.pupilCurrent.y += (this.pupilTarget.y - this.pupilCurrent.y) * 0.1;

    const px = this.pupilCurrent.x;
    const py = this.pupilCurrent.y;

    const blinkY = this.isBlinking ? (() => {
      this.blinkProgress += 0.2;
      if (this.blinkProgress >= 1) {
        this.blinkProgress = 1;
        setTimeout(() => { this.isBlinking = false; this.blinkProgress = 0; }, 50);
      }
      const t = this.blinkProgress;
      return t < 0.5 ? t * 2 : 2 - t * 2;
    })() : 0;

    const squish = blinkY * 35 + this.squintAmount * 18;

    const upperRy = Math.max(0, squish);
    const upperCy = 100 - (65 - squish);
    const lowerRy = Math.max(0, squish * 0.4);
    const lowerCy = 100 + (65 - squish * 0.4);

    this.upperLid.setAttribute('ry', String(upperRy));
    this.upperLid.setAttribute('cy', String(upperCy));
    this.lowerLid.setAttribute('ry', String(lowerRy));
    this.lowerLid.setAttribute('cy', String(lowerCy));

    this.iris.setAttribute('cx', String(px));
    this.iris.setAttribute('cy', String(py));
    this.pupil.setAttribute('cx', String(px));
    this.pupil.setAttribute('cy', String(py));
    this.highlight1.setAttribute('cx', String(px - 12));
    this.highlight1.setAttribute('cy', String(py - 14));
    this.highlight2.setAttribute('cx', String(px - 8));
    this.highlight2.setAttribute('cy', String(py - 10));
    this.highlight3.setAttribute('cx', String(px + 10));
    this.highlight3.setAttribute('cy', String(py - 18));

    this.blush.setAttribute('cx', String(px + 10));
    this.blush.setAttribute('cy', String(py + 32));

    const targetGlow = this.state === EyeState.LISTENING ? 0.5
      : this.state === EyeState.THINKING ? 0.35
      : this.state === EyeState.SPEAKING ? 0.4
      : this.state === EyeState.HAPPY ? 0.45
      : this.state === EyeState.CONFUSED ? 0.3
      : 0.15;

    this.glowIntensity += (targetGlow - this.glowIntensity) * 0.08;

    const color = this.state === EyeState.LISTENING ? '255, 200, 100'
      : this.state === EyeState.SPEAKING ? '100, 220, 255'
      : '255, 200, 100';

    this.svg.style.filter = `drop-shadow(0 0 ${25 * this.glowIntensity}px rgba(${color}, ${this.glowIntensity}))`;
  }
}

export class RobotEye {
  constructor(svgId, warm = true) {
    this.svg = document.getElementById(svgId);
    this.warm = warm;
    const irisColors = warm ? WARM_IRIS : COOL_IRIS;

    this.left = new SingleEye(this.svg, 'left', irisColors);
    this.right = new SingleEye(this.svg, 'right', irisColors);

    this.state = EyeState.IDLE;
    this.renderLoop();
  }

  setState(newState) {
    this.state = newState;
    this.left.setState(newState);
    this.right.setState(newState);
  }

  setPupilTarget(x, y) {
    this.left.setPupilTarget(x, y);
    this.right.setPupilTarget(x, y);
  }

  setListeningSide(side) {
  }

  renderLoop() {
    this.left.update();
    this.right.update();
    requestAnimationFrame(() => this.renderLoop());
  }
}
