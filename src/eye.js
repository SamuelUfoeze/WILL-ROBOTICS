export const EyeState = {
  IDLE: 'idle',
  LISTENING: 'listening',
  THINKING: 'thinking',
  SPEAKING: 'speaking',
  HAPPY: 'happy',
  CONFUSED: 'confused',
  DISCONNECTED: 'disconnected',
};

export class RobotEye {
  constructor(svgId) {
    this.svg = document.getElementById(svgId);
    this.state = EyeState.IDLE;

    // Element references
    this.leftGroup = document.getElementById('left-eye-group');
    this.rightGroup = document.getElementById('right-eye-group');
    this.mouthGroup = document.getElementById('mouth-group');

    // Expression lists for toggling visibility
    this.leftLayers = {
      neutral: document.getElementById('left-eye-neutral'),
      happy: document.getElementById('left-eye-happy'),
      wink: document.getElementById('left-eye-wink'),
      sleep: document.getElementById('left-eye-sleep'),
    };

    this.rightLayers = {
      neutral: document.getElementById('right-eye-neutral'),
      happy: document.getElementById('right-eye-happy'),
      wink: document.getElementById('right-eye-wink'),
      sleep: document.getElementById('right-eye-sleep'),
    };

    this.mouthLayers = {
      smile: document.getElementById('mouth-smile'),
      flat: document.getElementById('mouth-flat'),
      open: document.getElementById('mouth-open'),
      sad: document.getElementById('mouth-sad'),
    };

    // Animation variables driven smoothly by LERP
    this.pupilTarget = { x: 0, y: 0 };
    this.pupilCurrent = { x: 0, y: 0 };

    this.leftScaleY = 1.0;
    this.rightScaleY = 1.0;

    this.mouthScaleY = 1.0;
    this.mouthOscillate = 0; // Driven for talking sync

    // Timers
    this.lastBlinkTime = Date.now();
    this.blinkDuration = 110; // Complete blink cycle in ms
    this.blinkInterval = 3000;
    this.isBlinking = false;
    this.blinkStartTime = 0;

    this.init();
  }

  init() {
    this.setExpression('neutral', 'neutral', 'smile');
    this.startIdleBehavior();
    this.renderLoop();
  }

  setExpression(leftExp, rightExp, mouthExp) {
    // Left eye layer toggle
    Object.keys(this.leftLayers).forEach((key) => {
      const el = this.leftLayers[key];
      if (el) el.classList.toggle('hidden', key !== leftExp);
    });

    // Right eye layer toggle
    Object.keys(this.rightLayers).forEach((key) => {
      const el = this.rightLayers[key];
      if (el) el.classList.toggle('hidden', key !== rightExp);
    });

    // Mouth layer toggle
    Object.keys(this.mouthLayers).forEach((key) => {
      const el = this.mouthLayers[key];
      if (el) el.classList.toggle('hidden', key !== mouthExp);
    });
  }

  setState(newState) {
    if (this.state === newState) return;
    this.state = newState;

    switch (newState) {
      case EyeState.IDLE:
        this.setExpression('neutral', 'neutral', 'smile');
        break;

      case EyeState.LISTENING:
        this.setExpression('neutral', 'neutral', 'open');
        break;

      case EyeState.THINKING:
        // Playful thinking/slant (Image 1 style)
        this.setExpression('wink', 'neutral', 'flat');
        break;

      case EyeState.SPEAKING:
        this.setExpression('neutral', 'neutral', 'open');
        break;

      case EyeState.HAPPY:
        // Happy screen style (Image 2 style)
        this.setExpression('happy', 'happy', 'smile');
        break;

      case EyeState.CONFUSED:
        this.setExpression('wink', 'happy', 'sad');
        break;

      case EyeState.DISCONNECTED:
        this.setExpression('sleep', 'sleep', 'flat');
        break;
    }
  }

  startIdleBehavior() {
    // Random eye movements
    setInterval(() => {
      if (this.state === EyeState.IDLE) {
        this.pupilTarget = {
          x: (Math.random() - 0.5) * 16,
          y: (Math.random() - 0.5) * 10,
        };
      } else if (this.state === EyeState.LISTENING) {
        // More active/curious movements
        this.pupilTarget = {
          x: (Math.random() - 0.5) * 24,
          y: (Math.random() - 0.5) * 14,
        };
      }
    }, 1800);

    // Randomize blink intervals
    setInterval(() => {
      if (!this.isBlinking && this.state !== EyeState.DISCONNECTED) {
        this.isBlinking = true;
        this.blinkStartTime = Date.now();
      }
    }, 2800 + Math.random() * 2000);
  }

  renderLoop() {
    const now = Date.now();

    // 1. Handle Smooth Blinking without setTimeouts (pure math-driven)
    if (this.isBlinking) {
      const elapsed = now - this.blinkStartTime;
      const progress = elapsed / this.blinkDuration;

      if (progress >= 1.0) {
        this.isBlinking = false;
        this.leftScaleY = 1.0;
        this.rightScaleY = 1.0;
      } else {
        // Curve to represent quick shut, slightly slower open
        const scale = progress < 0.4 
          ? 1.0 - (progress / 0.4) 
          : (progress - 0.4) / 0.6;
        
        // Clamp between 0.05 (almost closed) and 1.0
        const clampedScale = Math.max(0.05, Math.min(1.0, scale));

        this.leftScaleY = clampedScale;
        this.rightScaleY = clampedScale;
      }
    } else {
      this.leftScaleY = 1.0;
      this.rightScaleY = 1.0;
    }

    // 2. Handle Speak Oscillation (Lipsync)
    if (this.state === EyeState.SPEAKING) {
      this.mouthOscillate += 0.25;
      const activeMouthScale = 0.5 + Math.abs(Math.sin(this.mouthOscillate)) * 0.8;
      
      // Toggle between open and smile/flat layers for animated speaking look
      const frame = Math.floor(now / 150) % 3;
      if (frame === 0) {
        this.setExpression('neutral', 'neutral', 'open');
      } else if (frame === 1) {
        this.setExpression('neutral', 'neutral', 'smile');
      } else {
        this.setExpression('neutral', 'neutral', 'flat');
      }
      this.mouthScaleY = activeMouthScale;
    } else {
      this.mouthScaleY = 1.0;
    }

    // 3. Smooth Eye Looks via LERP
    this.pupilCurrent.x += (this.pupilTarget.x - this.pupilCurrent.x) * 0.12;
    this.pupilCurrent.y += (this.pupilTarget.y - this.pupilCurrent.y) * 0.12;

    const px = this.pupilCurrent.x;
    const py = this.pupilCurrent.y;

    // Apply smooth transformations to groups
    if (this.leftGroup) {
      this.leftGroup.setAttribute(
        'transform',
        `translate(${110 + px}, ${100 + py}) scale(1, ${this.leftScaleY})`
      );
    }

    if (this.rightGroup) {
      this.rightGroup.setAttribute(
        'transform',
        `translate(${330 + px}, ${100 + py}) scale(1, ${this.rightScaleY})`
      );
    }

    if (this.mouthGroup) {
      this.mouthGroup.setAttribute(
        'transform',
        `translate(220, 185) scale(1, ${this.mouthScaleY})`
      );
    }

    requestAnimationFrame(() => this.renderLoop());
  }
}
