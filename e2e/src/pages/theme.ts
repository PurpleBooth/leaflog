// Page object: the theme harness (17) — the app framed by a stand-in
// Home Assistant parent. Owns the palette-adoption observations (oklch
// colour probing inside the harness iframe) and the parent-theme
// choreography; the standalone fallback checks share this colour math.
// The harness page is remembered module-side (workers: 1); the frame
// is re-derived per step because the app reloads it on scheme flips.

import { expect, type Frame, type Page } from '@playwright/test';
import { url } from '../helpers';

interface Palette {
  primary: string;
  accent: string;
  background: string;
  card: string;
  text: string;
}

const HARNESS: Record<'light' | 'dark', Palette> = {
  light: {
    primary: '#3f51b5',
    accent: '#ff9800',
    background: '#fafafa',
    card: '#ffffff',
    text: '#212121',
  },
  dark: {
    primary: '#b39ddb',
    accent: '#ffb74d',
    background: '#111111',
    card: '#1c1c1c',
    text: '#e1e1e1',
  },
};

function linearize(channel: number): number {
  const scaled = channel / 255;
  return scaled <= 0.04045
    ? scaled / 12.92
    : Math.pow((scaled + 0.055) / 1.055, 2.4);
}

function oklchOfHex(hex: string): [number, number, number] {
  const r = linearize(parseInt(hex.slice(1, 3), 16));
  const g = linearize(parseInt(hex.slice(3, 5), 16));
  const b = linearize(parseInt(hex.slice(5, 7), 16));
  const l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
  const m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
  const s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
  const lC = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const aOpponent = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bOpponent = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [
    lC,
    Math.hypot(aOpponent, bOpponent),
    (Math.atan2(bOpponent, aOpponent) * 180) / Math.PI,
  ];
}

function parseColor(value: string): [number, number, number] {
  const oklch = value.match(/oklch\(([\d.]+)\s+([\d.]+)\s+([\d.]+)/);
  if (oklch) {
    return [
      Number.parseFloat(oklch[1]!),
      Number.parseFloat(oklch[2]!),
      Number.parseFloat(oklch[3]!),
    ];
  }
  const rgba = value.match(/rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)/);
  if (rgba) {
    const hex = `#${[1, 2, 3]
      .map((group) => {
        const channel = Math.round(Number.parseFloat(rgba[group]!));
        return channel.toString(16).padStart(2, '0');
      })
      .join('')}`;
    return oklchOfHex(hex);
  }
  throw new Error(`expected an oklch() or rgb() computed value, got ${value}`);
}

function expectCloseTo(actual: [number, number, number], expected: [number, number, number]): void {
  actual.forEach((value, axis) => {
    const expectedValue = expected[axis]!;
    const raw = Math.abs(value - expectedValue);
    // The hue axis is a circle: 179° and -179° name the same hue.
    const delta = axis === 2 && raw > 180 ? 360 - raw : raw;
    expect(delta, `oklch axis ${axis}: got ${value}, want ${expectedValue}`).toBeLessThan(0.01);
  });
}

function appFrame(page: Page): Frame {
  const frame = page.frame({
    url: (u) => u.pathname === url('/'),
  });
  if (!frame) {
    throw new Error('the harness must frame the app under the ingress prefix');
  }
  return frame;
}

async function probeColor(frame: Frame, classes: string, property: string): Promise<string> {
  return frame.evaluate(
    ({ probeClasses, styleProperty }) => {
      const probe = document.createElement('span');
      probe.className = probeClasses;
      document.body.appendChild(probe);
      const value = getComputedStyle(probe).getPropertyValue(styleProperty);
      probe.remove();
      return value;
    },
    { probeClasses: classes, styleProperty: property },
  );
}

// The harness page is remembered module-side (workers: 1); the frame
// is re-derived per step because the app reloads it on scheme flips.
let harnessPage: Page | null = null;

export class ThemeHarness {
  constructor(private readonly page: Page) {}

  async open(): Promise<this> {
    harnessPage = this.page;
    await this.page.goto(url('/theme-harness'));
    return this;
  }

  private frame(): Frame {
    return appFrame(harnessPage ?? this.page);
  }

  /** The parent publishes a theme change; the app re-adopts it live,
   *  without reloading. */
  async flipToDark(): Promise<this> {
    await this.page.evaluate('window.setHaTheme("dark")');
    return this;
  }

  /** The app picked up the parent's colour scheme — polled, because
   *  adoption lands a beat after the harness loads. */
  async expectAdoptedScheme(scheme: 'light' | 'dark'): Promise<this> {
    const frame = this.frame();
    await expect
      .poll(async () => frame.evaluate('document.documentElement.style.colorScheme'))
      .toBe(scheme);
    return this;
  }

  /** The colour scheme already settled (the palette step polled for
   *  it), so a direct read names it without waiting. */
  async expectFollowsScheme(scheme: 'light' | 'dark'): Promise<this> {
    expect(await this.frame().evaluate('document.documentElement.style.colorScheme')).toBe(scheme);
    return this;
  }

  async expectParentLightPalette(): Promise<this> {
    const frame = this.frame();
    await this.expectAdoptedScheme('light');
    const palette = HARNESS.light;
    const bodyBg = await frame.evaluate<string>(
      () => getComputedStyle(document.body).backgroundColor,
    );
    expectCloseTo(parseColor(bodyBg), oklchOfHex(palette.background));
    const card = await probeColor(frame, 'bg-base-100', 'background-color');
    expectCloseTo(parseColor(card), oklchOfHex(palette.card));
    const text = await frame.evaluate<string>(() => getComputedStyle(document.body).color);
    expectCloseTo(parseColor(text), oklchOfHex(palette.text));
    const primary = await probeColor(frame, 'bg-primary', 'background-color');
    expectCloseTo(parseColor(primary), oklchOfHex(palette.primary));
    return this;
  }

  async expectParentDarkPalette(): Promise<this> {
    const frame = this.frame();
    await this.expectAdoptedScheme('dark');
    const palette = HARNESS.dark;
    const bodyBg = await frame.evaluate<string>(
      () => getComputedStyle(document.body).backgroundColor,
    );
    expectCloseTo(parseColor(bodyBg), oklchOfHex(palette.background));
    const primary = await probeColor(frame, 'bg-primary', 'background-color');
    expectCloseTo(parseColor(primary), oklchOfHex(palette.primary));
    const text = await frame.evaluate<string>(() => getComputedStyle(document.body).color);
    expectCloseTo(parseColor(text), oklchOfHex(palette.text));
    return this;
  }
}

// --- standalone fallback: no parent theme -----------------------------

/** The app loading on its own: no harness parent, light media forced
 *  so the built-in palette decides. */
export async function loadStandaloneApp(page: Page): Promise<void> {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(url('/'));
  await expect(page.getByRole('heading', { name: 'Leaflog' })).toBeVisible();
}

export async function expectBuiltInLightPalette(page: Page): Promise<void> {
  const bodyBg = await page.evaluate<string>(
    () => getComputedStyle(document.body).backgroundColor,
  );
  expectCloseTo(parseColor(bodyBg), oklchOfHex('#f4f7f2'));
}

export async function expectNoInlineOverride(page: Page): Promise<void> {
  const overrides = await page.evaluate(
    'document.documentElement.style.getPropertyValue("--color-base-200")',
  );
  expect(overrides, 'no adoption means no inline override').toBe('');
}
