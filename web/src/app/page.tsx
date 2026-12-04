'use client';

import { useRef, useState } from 'react';
import { TitleScreen } from '@/components/game/TitleScreen';
import { GameHud } from '@/components/game/GameHud';
import { useGame } from '@/game/store';

export default function Home() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const phase = useGame((s) => s.phase);
  const setPhase = useGame((s) => s.setPhase);
  const [mounted, setMounted] = useState(false);

  return (
    <main className="fixed inset-0 overflow-hidden bg-black">
      <canvas
        ref={canvasRef}
        className="block h-full w-full"
        style={{ display: phase === 'menu' ? 'none' : 'block' }}
      />
      {phase === 'menu' ? (
        <TitleScreen
          canvasRef={canvasRef}
          onStarted={() => {
            setMounted(true);
            setPhase('playing');
          }}
        />
      ) : (
        mounted && <GameHud />
      )}
    </main>
  );
}
