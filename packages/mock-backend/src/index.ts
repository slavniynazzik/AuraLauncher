import { createHash, randomUUID } from 'node:crypto';
import type {
  BackendApi,
  ClientManifest,
  LauncherConfig,
  NewsItem,
  ServerInfo,
  Session,
} from '@aura/shared';

const delay = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const SERVER: ServerInfo = {
  name: 'AuraCraft',
  tagline: 'Ванильное выживание',
  description:
    'Уютный сервер без лишних плагинов: чистая механика, дружное комьюнити и сезонные ивенты. Заходи и строй свою историю.',
  host: 'play.aura-craft.example',
  port: 25565,
  version: '1.21.11',
  online: 47,
  maxOnline: 100,
  tags: ['Vanilla', '1.21.11', 'Выживание'],
  players: [
    { name: 'Nikitin', role: 'Основатель', hours: 2340, hue: 14, online: true },
    { name: 'Mira', role: 'Архитектор', hours: 1840, hue: 328, online: true },
    { name: 'Kestrel', role: 'Краснокаменщик', hours: 1210, hue: 268, online: true },
    { name: 'Sol', role: 'Исследователь', hours: 980, hue: 44, online: true },
    { name: 'Vortex', role: 'Фермер', hours: 760, hue: 170, online: true },
    { name: 'Lumen', role: 'Шахтёр', hours: 615, hue: 205, online: false },
    { name: 'Rin', role: 'Строитель', hours: 540, hue: 95, online: false },
  ],
};

const NEWS: NewsItem[] = [
  {
    id: 'season-4',
    title: 'Сезон IV: «Северный предел»',
    excerpt: 'Новый мир, обновлённая карта ресурсов и стартовый город на берегу замёрзшего фьорда.',
    body:
      'Четвёртый сезон стартовал 14 декабря. Мир сгенерирован заново на 1.21.11: исследованные чанки расширены до 12 000 блоков, а на севере появился ледяной архипелаг с редкими структурами. Стартовый город перенесён к фьорду — там же открыт общий склад и портал в Незер. Все постройки прошлых сезонов доступны в архиве на отдельном мире.',
    tag: 'Сезон',
    date: '2026-12-14T10:00:00.000Z',
    accent: ['#E2545B', '#F29A5B'],
    icon: 'crown',
  },
  {
    id: 'winter-event',
    title: 'Зимний ивент «Маяки севера»',
    excerpt: 'Собирайте осколки льда на архипелаге и обменивайте их на уникальные плащи и декор.',
    body:
      'До 15 января на сервере проходит зимний ивент. Осколки льда выпадают из ледяных скелетов и спрятаны в сундуках на архипелаге. Награды: плащ «Полярное сияние», светящиеся фонари, ледяные скульптуры и титул в чате. Прогресс ивента отображается в игре командой /event.',
    tag: 'Ивент',
    date: '2026-12-18T09:30:00.000Z',
    accent: ['#4E8DF5', '#7FD7F7'],
    icon: 'spark',
  },
  {
    id: 'economy-update',
    title: 'Обновление экономики и аукциона',
    excerpt: 'Новый аукцион, история сделок и защита от случайных продаж по неверной цене.',
    body:
      'Мы переписали плагин аукциона: теперь у каждой сделки есть история, а при выставлении предмета дешевле рыночной цены появляется подтверждение. Добавлены налоги на крупные лоты и еженедельная ярмарка по субботам в 19:00 по Москве.',
    tag: 'Обновление',
    date: '2026-12-10T16:00:00.000Z',
    accent: ['#8C6BF5', '#D08CF7'],
    icon: 'sword',
  },
  {
    id: 'rules-refresh',
    title: 'Правила сезона и новые роли',
    excerpt: 'Коротко о том, что изменилось: гриферство, освещение, общественные фермы и роли в Discord.',
    body:
      'Правила стали короче: всё, что не запрещено явно, разрешено, если не мешает другим игрокам. Обновлены требования к освещению построек в общем мире и к общественным фермам. В Discord появились роли «Строитель», «Ивент-мастер» и «Посол» — заявки принимаются в канале #заявки.',
    tag: 'Правила',
    date: '2026-12-05T12:00:00.000Z',
    accent: ['#3FA77A', '#A7D86B'],
    icon: 'leaf',
  },
];

const CONFIG: LauncherConfig = {
  version: '1.21.11',
  javaMajor: 21,
  memoryMb: 4096,
};

function demoUuid(login: string): string {
  const hex = createHash('sha1').update(`aura-demo:${login.toLowerCase()}`).digest('hex');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(13, 16)}-a${hex.slice(17, 20)}-${hex.slice(20, 32)}`;
}

function demoName(login: string): string {
  const clean = login.replace(/[^A-Za-z0-9_]/g, '').slice(0, 16) || 'Player';
  return clean.charAt(0).toUpperCase() + clean.slice(1);
}

/**
 * In-process demo implementation of the backend contract. Mirrors the future
 * HTTP backend and lets the launcher work without a server.
 */
export class DemoBackend implements BackendApi {
  readonly mode = 'demo' as const;

  /** Demo refresh tokens are self-contained, so sessions survive an app restart. */
  private encodeRefresh(profile: Session['profile']): string {
    return `demo.${Buffer.from(JSON.stringify(profile), 'utf8').toString('base64url')}.${randomUUID()}`;
  }

  async login(login: string, password: string): Promise<Session> {
    await delay(350);
    if (login.trim().length < 2) throw new Error('Логин слишком короткий');
    if (password.length < 4) throw new Error('Пароль должен быть не короче 4 символов');
    const name = demoName(login.trim());
    const profile = { uuid: demoUuid(name), name };
    return {
      accessToken: `demo.${randomUUID()}`,
      refreshToken: this.encodeRefresh(profile),
      expiresAt: Date.now() + 60 * 60 * 1000,
      profile,
      yggdrasilRoot: null,
    };
  }

  async refresh(refreshToken: string): Promise<Session> {
    await delay(150);
    const [prefix, payload] = refreshToken.split('.');
    if (prefix !== 'demo' || !payload) throw new Error('Сессия истекла — войдите заново');
    let profile: Session['profile'];
    try {
      profile = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8')) as Session['profile'];
    } catch {
      throw new Error('Сессия истекла — войдите заново');
    }
    if (!profile?.name || !profile?.uuid) throw new Error('Сессия истекла — войдите заново');
    return {
      accessToken: `demo.${randomUUID()}`,
      refreshToken: this.encodeRefresh(profile),
      expiresAt: Date.now() + 60 * 60 * 1000,
      profile,
      yggdrasilRoot: null,
    };
  }

  async logout(accessToken: string): Promise<void> {
    void accessToken;
    await delay(80);
  }

  async getServer(): Promise<ServerInfo> {
    await delay(120);
    return { ...SERVER, players: SERVER.players.map((p) => ({ ...p })) };
  }

  async getNews(): Promise<NewsItem[]> {
    await delay(100);
    return NEWS.map((item) => ({ ...item }));
  }

  async getClientManifest(accessToken: string): Promise<ClientManifest> {
    if (!accessToken) throw new Error('Требуется авторизация');
    return { version: CONFIG.version, files: [] };
  }

  async getLauncherConfig(): Promise<LauncherConfig> {
    return { ...CONFIG };
  }
}
