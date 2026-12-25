/**
 * More wallpapers that are drawn and not stored: a few shapes and gradients each, so that also an old
 * computer has them at once. Every one has colors for the day and for the night.
 */

/** The same numbers every time, so a wallpaper always looks the same. */
export function numbers(seed) {
  let state = seed;
  return () => {
    state = (state * 16807) % 2147483647;
    return state / 2147483647;
  };
}

function start(canvas, width, height) {
  canvas.width = width;
  canvas.height = height;
  return canvas.getContext('2d', { alpha: false });
}

function fade(context, colors, x0, y0, x1, y1) {
  const gradient = context.createLinearGradient(x0, y0, x1, y1);
  colors.forEach((color, i) => gradient.addColorStop(i / (colors.length - 1), color));
  return gradient;
}

function glow(context, x, y, radius, color, middle = 0) {
  const gradient = context.createRadialGradient(x, y, radius * middle, x, y, radius);
  // Always the same color, only weaker. It ends softly, so nobody sees where.
  const strength = parseInt(color.slice(7) || 'ff', 16);
  for (let at = 0; at <= 8; at++) {
    const rest = Math.round(strength * (1 - at / 8) ** 2);
    gradient.addColorStop(at / 8, color.slice(0, 7) + rest.toString(16).padStart(2, '0'));
  }
  context.fillStyle = gradient;
  context.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

const fill = (context, style) => {
  context.fillStyle = style;
  context.fillRect(0, 0, context.canvas.width, context.canvas.height);
};

function shadow(context, color, blur, y = 0) {
  context.shadowColor = color;
  context.shadowBlur = blur;
  context.shadowOffsetY = y;
}

function stars(context, count, reach, seed) {
  const { width, height } = context.canvas;
  const next = numbers(seed);
  for (let i = 0; i < count; i++) {
    const [x, y, light] = [next() * width, next() ** 1.4 * height * reach, next()];
    context.fillStyle = `rgba(255,255,255,${0.2 + light * 0.6})`;
    context.beginPath();
    context.arc(x, y, (width / 1920) * (0.5 + light * 0.9), 0, 7);
    context.fill();
  }
}

/** The outline of hills: some waves on top of each other, the small ones with less height. */
const ridge = (seed, rough) => {
  const next = numbers(seed);
  const waves = [1, 2.3, 4.7, 9.1, 19, 37, 71].map((speed, i) => [
    speed * (0.8 + next() * 0.4),
    next() * 7,
    rough ** i,
  ]);
  return (u) => waves.reduce((sum, [speed, at, size]) => sum + Math.sin(u * speed + at) * size, 0);
};

function hill(context, line, base, size, style) {
  const { width, height } = context.canvas;
  const step = Math.max(1, width / 700);
  context.beginPath();
  context.moveTo(0, height);
  for (let x = 0; x <= width + step; x += step) context.lineTo(x, base - line(x / width) * size);
  context.lineTo(width, height);
  context.fillStyle = style;
  context.fill();
}

/* ---------- The wallpapers ---------- */

/** Curtains of light over dark hills. By day it is the sky before the sun comes up. */
const aurora = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  fill(context, fade(context, colors.sky, 0, 0, 0, height));
  if (colors.stars) stars(context, 220, 0.7, 11);
  // Drawn small and made large, which softens it for free.
  const small = document.createElement('canvas');
  const [w, h] = [240, 135];
  const soft = start(small, w, h);
  soft.globalCompositeOperation = 'lighter';
  colors.curtains.forEach(([color, base, tall, seed]) => {
    const [way, strength] = [ridge(seed, 0.42), ridge(seed + 5, 0.6)];
    for (let x = 0; x < w; x++) {
      const u = x / w;
      const foot = h * (base + way(u * 1.3) * 0.1);
      const top = foot - h * tall * (0.75 + strength(u * 2) * 0.16);
      const gradient = soft.createLinearGradient(0, top, 0, foot + h * 0.06);
      gradient.addColorStop(0, '#000');
      gradient.addColorStop(0.8, color);
      gradient.addColorStop(1, '#000');
      soft.globalAlpha = Math.min(1, Math.max(0.1, 0.55 + strength(u * 5) * 0.28));
      soft.fillStyle = gradient;
      soft.fillRect(x, top, 1, foot - top + h * 0.06);
    }
  });
  context.imageSmoothingQuality = 'high';
  context.globalCompositeOperation = 'screen';
  context.globalAlpha = colors.strength;
  context.drawImage(small, 0, 0, width, height);
  context.globalAlpha = 1;
  context.globalCompositeOperation = 'source-over';
  colors.hills.forEach((pair, i) => {
    const base = height * (0.84 + i * 0.09);
    const style = fade(context, pair, 0, base - height * 0.1, 0, height);
    hill(context, ridge(31 + i * 7, 0.45), base, height * 0.045, style);
  });
};

/** Mountains one behind the other, paler the farther they are. */
const peaks = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  fill(context, fade(context, colors.sky, 0, 0, 0, height * 0.75));
  if (colors.stars) stars(context, 160, 0.45, 5);
  const [x, y, size] = [width * 0.68, height * 0.3, Math.min(width, height) * 0.055];
  glow(context, x, y, size * 9, colors.halo);
  context.fillStyle = colors.sun;
  context.beginPath();
  context.arc(x, y, size, 0, 7);
  context.fill();
  colors.hills.forEach((pair, i) => {
    const base = height * (0.46 + i * 0.125);
    const style = fade(context, pair, 0, base - height * 0.12, 0, base + height * 0.2);
    hill(context, ridge(3 + i * 13, 0.6), base, height * (0.085 - i * 0.004), style);
  });
};

/** Woods in the mist. */
const pines = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  fill(context, fade(context, colors.sky, 0, 0, 0, height));
  glow(context, width * 0.3, height * 0.22, Math.max(width, height) * 0.45, colors.halo);
  colors.rows.forEach((color, i) => {
    const next = numbers(17 + i * 29);
    const line = ridge(41 + i * 9, 0.5);
    const base = height * (0.5 + i * 0.14);
    const tall = height * (0.1 + i * 0.055);
    const ground = (at) => base - line(at / width) * height * 0.035;
    context.beginPath();
    context.moveTo(0, height);
    for (let at = 0; at <= width + 8; at += 8) context.lineTo(at, ground(at));
    context.lineTo(width, height);
    for (let at = -tall * 0.2; at < width + tall * 0.2; at += tall * (0.14 + next() * 0.3)) {
      const size = tall * (0.55 + next() * 0.6);
      const foot = ground(at) + tall * 0.1;
      // Down the one side in steps, and up the other.
      context.moveTo(at, foot - size);
      const steps = 7;
      for (const side of [1, -1])
        for (let n = 0; n < steps; n++) {
          const level = side > 0 ? n + 1 : steps - n;
          const wide = size * 0.25 * (level / steps) * (0.85 + next() * 0.3) * side;
          const low = foot - size * (1 - level / steps);
          const inner = [at + wide * 0.55, low - size * 0.035];
          if (side > 0) context.lineTo(at + wide, low);
          context.lineTo(...inner);
          if (side < 0) context.lineTo(at + wide, low);
        }
      context.closePath();
    }
    const top = base - tall;
    context.fillStyle = fade(context, color, 0, top, 0, base + height * 0.16);
    context.fill();
  });
};

/** Layers of cut paper, each with the shadow of the one above. */
const canyon = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  const size = Math.max(width, height * 1.6);
  const [x, y] = [width * 0.6, height * 0.46];
  fill(context, colors.layers[0]);
  const holes = colors.layers.length - 1;
  for (let i = 1; i <= holes; i++) {
    const radius = size * (0.07 + (i / holes) ** 1.25 * 0.62);
    const line = ridge(7 + i * 3, 0.5);
    context.beginPath();
    context.rect(-size, -size, size * 4, size * 4);
    for (let step = 0; step <= 180; step++) {
      const angle = (-step / 180) * Math.PI * 2;
      const wave =
        1 + 0.13 * Math.sin(angle * 2 + i * 0.5) + 0.07 * Math.sin(angle * 3 - i * 0.8 + line(0.2));
      const [cx, cy] = [Math.cos(angle) * radius * wave, Math.sin(angle) * radius * wave * 0.66];
      if (step) context.lineTo(x + cx, y + cy);
      else context.moveTo(x + cx, y + cy);
    }
    context.closePath();
    shadow(context, colors.shadow, size * 0.022, size * 0.006);
    context.fillStyle = colors.layers[i];
    context.fill('evenodd');
  }
  shadow(context, 'transparent', 0);
};

/** Raked sand around a few stones. */
const garden = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  const size = Math.max(width, height * 1.5);
  fill(context, fade(context, colors.sand, 0, 0, width * 0.6, height));
  const stones = [
    [0.7, 0.56, 0.082, 0.74, -0.15],
    [0.815, 0.715, 0.04, 0.7, 0.3],
    [0.2, 0.2, 0.034, 0.78, 0.2],
  ];
  const gap = size * 0.0125;
  const ring = (radius, [x, y, , flat, turned], move) => {
    context.beginPath();
    context.ellipse(x * width, y * height + move, radius, radius * flat, turned, 0, 7);
    context.stroke();
  };
  context.lineWidth = gap * 0.3;
  // Straight lines first. The rings around the stones lie on top of them.
  for (const [style, move] of [
    [colors.dark, 0],
    [colors.light, gap * 0.32],
  ]) {
    context.strokeStyle = style;
    context.beginPath();
    for (let y = -gap; y < height + gap * 6; y += gap) {
      context.moveTo(0, y + move);
      context.bezierCurveTo(
        width * 0.3,
        y - gap * 4 + move,
        width * 0.6,
        y + gap * 4 + move,
        width,
        y + move,
      );
    }
    context.stroke();
  }
  for (const stone of [stones[2], stones[1], stones[0]]) {
    const [x, y, part, flat, turned] = stone;
    const radius = part * size;
    const rings = Math.round(4 + part * 70);
    context.fillStyle = colors.sand[1];
    context.beginPath();
    context.ellipse(
      x * width,
      y * height,
      radius + gap * (rings + 0.5),
      (radius + gap * (rings + 0.5)) * flat,
      turned,
      0,
      7,
    );
    context.fill();
    for (let i = 1; i <= rings; i++) {
      context.strokeStyle = colors.dark;
      ring(radius + gap * i, stone, 0);
      context.strokeStyle = colors.light;
      ring(radius + gap * i, stone, gap * 0.32);
    }
  }
  for (const [x, y, part, flat, turned] of stones) {
    const radius = part * size;
    context.save();
    context.translate(x * width, y * height);
    context.rotate(turned);
    context.scale(1, flat);
    const light = context.createRadialGradient(
      -radius * 0.35,
      -radius * 0.5,
      radius * 0.05,
      0,
      0,
      radius,
    );
    colors.stone.forEach((color, i) => light.addColorStop(i / (colors.stone.length - 1), color));
    shadow(context, colors.shade, radius * 0.35, radius * 0.16);
    context.fillStyle = light;
    context.beginPath();
    context.arc(0, 0, radius * 0.97, 0, 7);
    context.fill();
    context.restore();
  }
};

/** Balls with soft light on them. */
const orbs = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  const size = Math.max(width, height * 1.4);
  fill(context, fade(context, colors.back, 0, 0, width * 0.5, height));
  const places = [
    [0.16, 0.24, 0.05],
    [0.9, 0.14, 0.075],
    [0.44, 0.17, 0.026],
    [0.72, 0.52, 0.17],
    [0.3, 0.78, 0.115],
    [0.52, 0.66, 0.04],
    [0.95, 0.86, 0.06],
    [0.05, 0.62, 0.03],
  ];
  places.forEach(([px, py, part], i) => {
    const [light, body, dark] = colors.balls[i % colors.balls.length];
    const [x, y, radius] = [px * width, py * height, part * size];
    const gradient = context.createRadialGradient(
      x - radius * 0.38,
      y - radius * 0.45,
      radius * 0.04,
      x,
      y,
      radius * 1.05,
    );
    gradient.addColorStop(0, light);
    gradient.addColorStop(0.5, body);
    gradient.addColorStop(0.92, dark);
    // Light that comes back from the wall.
    gradient.addColorStop(1, body);
    shadow(context, colors.shadow, radius * 0.7, radius * 0.4);
    context.fillStyle = gradient;
    context.beginPath();
    context.arc(x, y, radius, 0, 7);
    context.fill();
  });
  shadow(context, 'transparent', 0);
};

/** A large flower of thin petals. */
const petals = (colors) => (canvas, width, height) => {
  const context = start(canvas, width, height);
  const size = Math.max(width, height * 1.5);
  fill(context, fade(context, colors.back, 0, 0, width * 0.3, height));
  context.translate(width * 0.64, height * 0.56);
  for (const [count, length, wide, turned, tone] of [
    [11, 0.46, 0.15, 0, 0],
    [10, 0.34, 0.12, 0.3, 1],
    [8, 0.22, 0.09, 0.1, 2],
    [6, 0.12, 0.06, 0.4, 3],
  ]) {
    const [far, near] = colors.petals[tone];
    const [long, half] = [length * size, wide * size];
    const style = fade(context, [near, far], 0, 0, long, 0);
    for (let i = 0; i < count; i++) {
      context.save();
      context.rotate(turned + (i / count) * Math.PI * 2);
      context.fillStyle = style;
      context.beginPath();
      context.moveTo(0, 0);
      context.bezierCurveTo(long * 0.3, -half * 1.1, long * 0.92, -half, long, -half * 0.08);
      context.bezierCurveTo(long * 0.96, half * 0.9, long * 0.35, half * 0.95, 0, 0);
      // A real shadow for each of them would take a second on a slow computer.
      context.strokeStyle = colors.shadow;
      for (const part of [0.024, 0.016, 0.009, 0.004]) {
        context.lineWidth = size * part;
        context.stroke();
      }
      context.fill();
      context.strokeStyle = colors.vein;
      context.lineWidth = size / 1600;
      context.stroke();
      context.restore();
    }
  }
  glow(context, 0, 0, size * 0.05, colors.heart, 0.2);
  context.setTransform(1, 0, 0, 1, 0, 0);
};

/** Colors that run into each other. */
const sorbet = (colors) => (canvas, width, height) => {
  const small = document.createElement('canvas');
  const [w, h] = [384, Math.round((384 * height) / width)];
  const soft = start(small, w, h);
  fill(soft, colors.back);
  for (const [color, x, y, radius] of colors.spots)
    glow(soft, x * w, y * h, radius * Math.max(w, h), color);
  const context = start(canvas, width, height);
  context.imageSmoothingQuality = 'high';
  context.drawImage(small, 0, 0, width, height);
};

const byTime = (draw, light, dark) => {
  const [day, night] = [draw(light), draw(dark)];
  return (canvas, width, height, isDark) => (isDark ? night : day)(canvas, width, height);
};

export const landscapes = {
  peaks: {
    name: 'Peaks',
    draw: byTime(
      peaks,
      {
        sky: ['#8fb4e0', '#f3cdbf', '#ffe3bd'],
        halo: '#fff3d6cc',
        sun: '#fffaf0',
        hills: [
          ['#c3b4d2', '#e9cfcf'],
          ['#9c98c6', '#cfbdd0'],
          ['#6f7bb2', '#a7a3c8'],
          ['#465a92', '#7683b4'],
          ['#243763', '#30477c'],
        ],
      },
      {
        sky: ['#070d22', '#16264d', '#2c3f6e'],
        stars: true,
        halo: '#9db8ff40',
        sun: '#eef2ff',
        hills: [
          ['#2a3b68', '#33467a'],
          ['#1f2e57', '#2a3a69'],
          ['#162346', '#1f2d57'],
          ['#0e1833', '#152143'],
          ['#070d1f', '#0a1228'],
        ],
      },
    ),
  },
  aurora: {
    name: 'Aurora',
    draw: byTime(
      aurora,
      {
        sky: ['#2f6fa8', '#7fb9cd', '#f0dfc6'],
        strength: 0.55,
        curtains: [
          ['#7de8b4', 0.5, 0.42, 3],
          ['#b58be8', 0.36, 0.34, 9],
        ],
        hills: [
          ['#4f7f93', '#3f6c80'],
          ['#24495c', '#183543'],
        ],
      },
      {
        sky: ['#030817', '#071a30', '#0d3040'],
        strength: 0.9,
        stars: true,
        curtains: [
          ['#18c987', 0.62, 0.5, 3],
          ['#14708f', 0.52, 0.42, 21],
          ['#7038b8', 0.4, 0.36, 9],
        ],
        hills: [
          ['#06161f', '#040e15'],
          ['#02080d', '#010406'],
        ],
      },
    ),
  },
  pines: {
    name: 'Pines',
    draw: byTime(
      pines,
      {
        sky: ['#dfe9e6', '#f4efe2', '#cfddd4'],
        halo: '#fffbe9e6',
        rows: [
          ['#b4cac3', '#dbe5dd'],
          ['#87a89f', '#bcd0c6'],
          ['#4f7a70', '#8fb0a3'],
          ['#1f4a43', '#376459'],
        ],
      },
      {
        sky: ['#0a151c', '#16282f', '#0e1c21'],
        halo: '#5f8f9640',
        rows: [
          ['#1d343a', '#243f44'],
          ['#142a2f', '#1b343a'],
          ['#0b1d21', '#12282d'],
          ['#040d10', '#071418'],
        ],
      },
    ),
  },
  canyon: {
    name: 'Canyon',
    draw: byTime(
      canyon,
      {
        shadow: '#5a140a80',
        layers: ['#ffe2b0', '#ffc98a', '#ffa96b', '#f98456', '#e95f4a', '#c94449', '#9c3148'],
      },
      {
        shadow: '#000000b0',
        layers: ['#e08a4f', '#b8573f', '#8c3a3a', '#672b36', '#4a2130', '#331828', '#20101d'],
      },
    ),
  },
  garden: {
    name: 'Garden',
    draw: byTime(
      garden,
      {
        sand: ['#f7f1e6', '#ece2d1'],
        dark: '#c9b89c70',
        light: '#ffffffb0',
        stone: ['#b9bcbd', '#7f8588', '#4b5155'],
        shade: '#6b553a80',
      },
      {
        sand: ['#2b2a2c', '#201f22'],
        dark: '#00000080',
        light: '#ffffff14',
        stone: ['#7b8086', '#43474d', '#1c1e22'],
        shade: '#000000c0',
      },
    ),
  },
  orbs: {
    name: 'Orbs',
    draw: byTime(
      orbs,
      {
        back: ['#efeafc', '#d5d8f5'],
        shadow: '#5a55a050',
        balls: [
          ['#ffffff', '#c9c2f7', '#9a8fe6'],
          ['#fff4e6', '#ffc7a6', '#f2957d'],
          ['#f2fffb', '#a9e6db', '#6cc0c0'],
        ],
      },
      {
        back: ['#1d1a33', '#0e0d1c'],
        shadow: '#00000090',
        balls: [
          ['#a79cf5', '#5448a8', '#251e58'],
          ['#ffb796', '#a8523f', '#4b1f26'],
          ['#8fe0d6', '#2c7a7c', '#0f3440'],
        ],
      },
    ),
  },
  petals: {
    name: 'Petals',
    draw: byTime(
      petals,
      {
        back: ['#fff6f4', '#fbdcdf'],
        shadow: '#b03a5a14',
        vein: '#ffffff70',
        heart: '#ffd27a',
        petals: [
          ['#ffd9dc', '#f59fb2'],
          ['#ffc4cd', '#ee7f9b'],
          ['#ffadbb', '#e2628a'],
          ['#ffc9a8', '#ee7d77'],
        ],
      },
      {
        back: ['#1c0f1d', '#0f0812'],
        shadow: '#00000038',
        vein: '#ffffff14',
        heart: '#ffb35c',
        petals: [
          ['#5a2347', '#2a1028'],
          ['#7a2c55', '#3a1433'],
          ['#9c3a63', '#4d1a3d'],
          ['#c45a62', '#6d2645'],
        ],
      },
    ),
  },
  sorbet: {
    name: 'Sorbet',
    draw: byTime(
      sorbet,
      {
        back: '#fff1d8',
        spots: [
          ['#ffd36b', 0.05, 0.05, 0.85],
          ['#ff9fb0', 1, 0.1, 0.85],
          ['#8fe3cf', 0.1, 1, 0.85],
          ['#a9c4ff', 0.95, 1, 0.85],
          ['#fff9ee', 0.45, 0.5, 0.45],
        ],
      },
      {
        back: '#15121f',
        spots: [
          ['#7a4a12', 0.05, 0.05, 0.85],
          ['#7d2347', 0.95, 0.05, 0.85],
          ['#0f5a55', 0.05, 1, 0.85],
          ['#2a3c8f', 0.95, 1, 0.9],
          ['#4a2f6b', 0.5, 0.45, 0.6],
        ],
      },
    ),
  },
};
