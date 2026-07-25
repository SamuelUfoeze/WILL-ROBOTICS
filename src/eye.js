const EyeState = {
  IDLE: 'idle',
  LISTENING: 'listening',
  THINKING: 'thinking',
  SPEAKING: 'speaking',
  HAPPY: 'happy',
  CONFUSED: 'confused',
  DISCONNECTED: 'disconnected',
};

class RobotEye {
  constructor(svgId) {
    this.svg = document.getElementById(svgId);
    this.state = EyeState.IDLE;
    this.blinkTimer = null;
    this.idleTimer = null;
    this.pupilTarget = { x: 100, y: 100 };
    this.pupilCurrent = { x: 100, y: 100 };

    this.sclera = document.getElementById('sclera');
    this.iris = document.getElementById('iris');
    this.pupil = document.getElementById('pupil');
    this.upperLid = document.getElementById('upper-lid');
    this.lowerLid = document.getElementById('lower-lid');
    this.highlight1 = document.getElementById('highlight-1');
    this.highlight2 = document.getElementById('highlight-2');
    this.eyeBg = document.getElementById('eye-bg');

    this.init();
  }

  init() {
    this.startBlinkCycle();
    this.startIdleAnimation();
    this.renderLoop();
  }

  setState(newState) {
    if (this.state === newState) return;
    const prev = this.state;
    this.state = newState;

    if (newState === EyeState.DISCONNECTED || newState === EyeState.DORMANT) {
      this.closeEye();
    } else {
      this.openEye();
    }

    if (newState === EyeState.HAPPY) {
      this.squintEye();
      setTimeout(() => this.setState(EyeState.IDLE), 1500);
    }
  }

  closeEye() {
    this.upperLid.setAttribute('ry', '40');
    this.upperLid.setAttribute('cy', '95');
    this.lowerLid.setAttribute('ry', '10');
    this.lowerLid.setAttribute('cy', '105');
  }

  openEye() {
    this.upperLid.setAttribute('ry', '0');
    this.upperLid.setAttribute('cy', '30');
    this.lowerLid.setAttribute('ry', '0');
    this.lowerLid.setAttribute('cy', '170');
  }

  squintEye() {
    this.upperLid.setAttribute('ry', '20');
    this.upperLid.setAttribute('cy', '80');
    this.lowerLid.setAttribute('ry', '15');
    this.lowerLid.setAttribute('cy', '115');
    setTimeout(() => this.openEye(), 1200);
  }

  blink() {
    const ry = parseFloat(this.upperLid.getAttribute('ry'));
    if (ry > 10) return;

    this.upperLid.setAttribute('ry', '35');
    this.upperLid.setAttribute('cy', '100');
    this.lowerLid.setAttribute('ry', '15');
    this.lowerLid.setAttribute('cy', '105');

    setTimeout(() => {
      this.upperLid.setAttribute('ry', '0');
      this.upperLid.setAttribute('cy', '30');
      this.lowerLid.setAttribute('ry', '0');
      this.lowerLid.setAttribute('cy', '170');
    }, 100);
  }

  startBlinkCycle() {
    this.blinkTimer = setInterval(() => {
      if (this.state === EyeState.IDLE || this.state === EyeState.LISTENING) {
        this.blink();
      }
    }, 3000 + Math.random() * 2000);
  }

  startIdleAnimation() {
    this.idleTimer = setInterval(() => {
      if (this.state === EyeState.IDLE) {
        this.pupilTarget = {
          x: 100 + (Math.random() - 0.5) * 10,
          y: 100 + (Math.random() - 0.5) * 6,
        };
      }
    }, 2000);
  }

  setPupilTarget(x, y) {
    this.pupilTarget = { x, y };
  }

  renderLoop() {
    this.pupilCurrent.x += (this.pupilTarget.x - this.pupilCurrent.x) * 0.08;
    this.pupilCurrent.y += (this.pupilTarget.y - this.pupilCurrent.y) * 0.08;

    const px = this.pupilCurrent.x;
    const py = this.pupilCurrent.y;

    this.iris.setAttribute('cx', px);
    this.iris.setAttribute('cy', py);
    this.pupil.setAttribute('cx', px);
    this.pupil.setAttribute('cy', py);
    this.highlight1.setAttribute('cx', px - 14);
    this.highlight1.setAttribute('cy', py - 14);
    this.highlight2.setAttribute('cx', px - 10);
    this.highlight2.setAttribute('cy', py - 10);

    const glowIntensity = this.state === EyeState.LISTENING ? 0.6
      : this.state === EyeState.THINKING ? 0.4
      : this.state === EyeState.CONFUSED ? 0.3
      : 0.2;

    this.svg.style.filter = `drop-shadow(0 0 ${30 * glowIntensity}px rgba(100, 200, 255, ${glowIntensity}))`;

    requestAnimationFrame(() => this.renderLoop());
  }
}

export { RobotEye, EyeState };
