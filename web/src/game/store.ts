// HUD state bridge: the 3D game writes, React reads.
import { create } from 'zustand';

export type Phase = 'menu' | 'playing';

export interface DialogueState {
  speaker: string;
  text: string;
  color: string; // css color
}

export interface ToastMsg {
  id: number;
  text: string;
}

export interface GameState {
  phase: Phase;
  chapter: number; // 1..6
  chapterTitle: string;
  chapterSubtitle: string;
  showChapterCard: boolean;
  objective: string;
  dialogue: DialogueState | null;
  hp: number;
  maxHp: number;
  logs: number; // boat-building progress
  logsNeeded: number;
  day: number; // voyage day
  atSea: boolean;
  seeds: number;
  cropsPlanted: number;
  cropsNeeded: number;
  epitaph: string; // final epilogue line
  showEnding: boolean;
  fps: number;
  shaderMode: string;
  toast: ToastMsg | null;
  prompt: string; // "Press E to ..." world prompt
  locked: boolean; // pointer lock availability hint

  setPhase: (p: Phase) => void;
  setChapter: (n: number, title: string, subtitle: string) => void;
  flashChapterCard: (ms: number) => void;
  setObjective: (o: string) => void;
  setDialogue: (d: DialogueState | null) => void;
  setHp: (hp: number, max: number) => void;
  setLogs: (n: number, needed: number) => void;
  setDay: (d: number) => void;
  setAtSea: (b: boolean) => void;
  setFarming: (seeds: number, planted: number, needed: number) => void;
  setEnding: (epitaph: string) => void;
  dismissEnding: () => void;
  setFps: (n: number) => void;
  setPrompt: (p: string) => void;
  showToast: (text: string) => void;
}

let toastId = 1;

export const useGame = create<GameState>((set, get) => ({
  phase: 'menu',
  chapter: 0,
  chapterTitle: '',
  chapterSubtitle: '',
  showChapterCard: false,
  objective: '',
  dialogue: null,
  hp: 100,
  maxHp: 100,
  logs: 0,
  logsNeeded: 6,
  day: 0,
  atSea: false,
  seeds: 0,
  cropsPlanted: 0,
  cropsNeeded: 8,
  epitaph: '',
  showEnding: false,
  fps: 60,
  shaderMode: 'Ray-marched ocean • volumetric light • wind grass',
  toast: null,
  prompt: '',
  locked: false,

  setPhase: (p) => set({ phase: p }),
  setChapter: (n, title, subtitle) =>
    set({ chapter: n, chapterTitle: title, chapterSubtitle: subtitle }),
  flashChapterCard: (ms) => {
    set({ showChapterCard: true });
    setTimeout(() => set({ showChapterCard: false }), ms);
  },
  setObjective: (o) => set({ objective: o }),
  setDialogue: (d) => set({ dialogue: d }),
  setHp: (hp, max) => set({ hp, maxHp: max }),
  setLogs: (n, needed) => set({ logs: n, logsNeeded: needed }),
  setDay: (d) => set({ day: d }),
  setAtSea: (b) => set({ atSea: b }),
  setFarming: (seeds, planted, needed) =>
    set({ seeds, cropsPlanted: planted, cropsNeeded: needed }),
  setEnding: (epitaph) => set({ epitaph, showEnding: true }),
  dismissEnding: () => set({ showEnding: false }),
  setFps: (n) => set({ fps: n }),
  setPrompt: (p) => set((s) => (s.prompt === p ? s : { prompt: p })),
  showToast: (text) => {
    const id = toastId++;
    set({ toast: { id, text } });
    setTimeout(() => {
      if (get().toast?.id === id) set({ toast: null });
    }, 2600);
  },
}));
