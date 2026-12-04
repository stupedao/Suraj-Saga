// The Suraj Saga — dialogue and chapters, ported verbatim from src/story.rs
// of stupedao/Suraj-Saga. A Vinland Saga-inspired tale.

export interface Line {
  speaker: string;
  text: string;
  color: string; // css color for the speaker name
}

const GOLD = '#f2c35c';
const SURAJ = '#75b8dc';
const ROHIT = '#d19e57';
const SHLOK = '#f08aa6';
const VARDHAN = '#c26658';
const FAMILY = '#9ee08a';

const line = (speaker: string, text: string, color: string): Line => ({ speaker, text, color });

export const CHAPTERS = [
  {
    n: 1,
    title: 'The Fields of Tabhi Pada',
    subtitle: 'CHAPTER I • BEFORE THE FIRE',
    objective: 'Talk to your father Rohit by the house',
  },
  {
    n: 2,
    title: 'The Day the Sails Came',
    subtitle: 'CHAPTER II • THE ARNALA RAID',
    objective: 'Defend Tabhi Pada — strike with SPACE / left click',
  },
  {
    n: 3,
    title: 'Ten Winters of Revenge',
    subtitle: 'CHAPTER III • THE LONG DETOUR',
    objective: 'Hunt the duel grounds — find the raiders',
  },
  {
    n: 4,
    title: 'A Boat for Two',
    subtitle: 'CHAPTER IV • ANOTHER KIND OF STRENGTH',
    objective: 'Gather 6 logs for the boat, then see Shlok at the dock',
  },
  {
    n: 5,
    title: 'Sixty-Nine Days at Sea',
    subtitle: 'CHAPTER V • BEYOND THE HORIZON',
    objective: 'Sail west — hold W to row, A/D to steer',
  },
  {
    n: 6,
    title: 'A Land Without War',
    subtitle: 'CHAPTER VI • GANJA LAND',
    objective: 'Plant the first field on Gangaland',
  },
] as const;

export function opening(): Line[] {
  return [
    line('NARRATOR', 'On the western coast of India lay Tabhi Pada, a village of rice fields, salt wind and quiet evenings. There, a boy named Suraj knew neither hatred nor war.', GOLD),
    line('ROHIT', 'Suraj, my son, a strong back can carry grain or a sword. Only one of those will feed you when you are old.', ROHIT),
    line('SURAJ', 'Then I will carry the grain, Baba. And tomorrow you can teach me to sail!', SURAJ),
  ];
}

export function rohitBeforeRaid(): Line[] {
  return [
    line('ROHIT', 'The monsoon was kind this year. Shlok Parmar has been waiting by the fields; perhaps you can help her gather the harvest.', ROHIT),
    line('SURAJ', 'Do you hear that, Baba? Drums... beyond the headland.', SURAJ),
    line('NARRATOR', 'Red and black sails rounded the point. The Vikings of Arnala had come to Tabhi Pada.', GOLD),
  ];
}

export function raidOpening(): Line[] {
  return [
    line('VARDHAN', 'I am Vardhan of Arnala. Leave your weapons, and your chief may decide how this ends.', VARDHAN),
    line('ROHIT', 'Tabhi Pada has no king. Only families. Suraj—stay behind me.', ROHIT),
    line('NARRATOR', 'Rohit held the raiders back so the villagers could escape. Vardhan\u2019s sword found him before Suraj could reach his side.', GOLD),
    line('SURAJ', 'Baba! ... Vardhan! Look at me! I will not run from you!', SURAJ),
  ];
}

export function firstDuelEnd(): Line[] {
  return [
    line('VARDHAN', 'Enough, boy. Your father died standing. Do not waste the life he gave you by dying on your knees.', VARDHAN),
    line('SURAJ', 'One day I will be strong enough. I will cross every sea and find you again.', SURAJ),
    line('NARRATOR', 'Suraj mistook revenge for a road home. It would become a road without an end.', GOLD),
  ];
}

export function revengeYear(year: 4 | 7): Line[] {
  if (year === 4)
    return [
      line('NARRATOR', 'Four winters. Suraj learned to read an enemy\u2019s shoulders, to turn steel aside, to keep moving when grief told him to stop.', GOLD),
      line('SHLOK PARMAR', 'You write of battles in every letter, Suraj. You never write whether you have eaten, or slept, or laughed.', SHLOK),
    ];
  return [
    line('NARRATOR', 'Seven winters. The boy from Tabhi Pada had become a feared duelist. Peace had become a language he no longer spoke.', GOLD),
    line('SURAJ', 'When Vardhan falls, this weight will fall with him. It has to.', SURAJ),
  ];
}

export function revengeEnd(): Line[] {
  return [
    line('VARDHAN', 'Ten years, Suraj. You have hunted me across half the world. Tell me—what will remain when this duel is over?', VARDHAN),
    line('SURAJ', 'Ten years... I thought every duel would bring Baba back. I never asked who I was becoming without him.', SURAJ),
    line('VARDHAN', 'Your vengeance is yours. I cannot return those winters to you. But you can choose what grows in the next one.', VARDHAN),
    line('NARRATOR', 'Suraj lowered his sword. For the first time in ten years, he heard the wind instead of the war inside it.', GOLD),
    line('SHLOK PARMAR', 'There are stories of an island beyond the western horizon. Gangaland—green all year, with soil no army has ever marched across. We could build a boat. Together.', SHLOK),
    line('SURAJ', 'No more revenge. Let us make something that can outlive us.', SURAJ),
  ];
}

export function boatReady(): Line[] {
  return [
    line('SHLOK PARMAR', 'You shaped the hull, I stitched the sail. Six lengths of good timber, sixty-nine measures of courage. She is ready.', SHLOK),
    line('SURAJ', 'If the stories are wrong, there may be nothing beyond the horizon.', SURAJ),
    line('SHLOK PARMAR', 'Then we will discover that together too. But I packed seeds. I intend to need them.', SHLOK),
  ];
}

export function voyageEntry(day: 1 | 23 | 46 | 68): Line[] {
  switch (day) {
    case 1:
      return [
        line('NARRATOR', 'DAY 1 — The coast disappeared behind them. Suraj and Shlok Parmar steered toward a place neither had ever seen.', GOLD),
        line('SHLOK PARMAR', 'Keep the bow into the larger waves. I will watch the sail. You watch the water.', SHLOK),
      ];
    case 23:
      return [
        line('NARRATOR', 'DAY 23 — Storms split the horizon. The little boat climbed black walls of water and descended into valleys of foam.', GOLD),
        line('SURAJ', 'I have faced armed men with less fear than this sea!', SURAJ),
        line('SHLOK PARMAR', 'The sea is not your enemy, Suraj. It does not hate you. That is why you must listen instead of fight.', SHLOK),
      ];
    case 46:
      return [
        line('NARRATOR', 'DAY 46 — Beneath a green aurora, they repaired the sail and shared the last sweet fruit from home.', GOLD),
        line('SURAJ', 'Baba would have liked you. I wish I had told you that before we left.', SURAJ),
        line('SHLOK PARMAR', 'You just did. And when we find our land, we will tell our children about him.', SHLOK),
      ];
    case 68:
      return [
        line('NARRATOR', 'DAY 68 — Birds at dawn. Not the black birds that followed raiding ships, but white island terns.', GOLD),
        line('SHLOK PARMAR', 'Suraj... green on the horizon. Not a sail. Land!', SHLOK),
      ];
  }
}

export function arrival(): Line[] {
  return [
    line('NARRATOR', 'DAY 69 — After sixty-nine days, their boat touched the shore of Gangaland. The island was real.', GOLD),
    line('SURAJ', 'We crossed all that water... and I do not want to hold a sword ever again.', SURAJ),
    line('SHLOK PARMAR', 'Then hold this hoe. The first field will be small. Our life here does not have to be.', SHLOK),
  ];
}

export function firstHarvest(): Line[] {
  return [
    line('SHLOK PARMAR', 'Look what your hands made, Suraj. No one had to lose anything for this harvest to exist.', SHLOK),
    line('SURAJ', 'Baba tried to tell me. A warrior can take a harvest in an hour. A farmer must be patient enough to make one.', SURAJ),
    line('NARRATOR', 'Seasons turned. Their small field became a farm, their boat became a memory, and their home filled with laughter.', GOLD),
  ];
}

export function familyEnding(): Line[] {
  return [
    line('RAJ', 'Papa! Sangitha says she can carry more grain than me. Tell her Gracious is not stronger than everyone!', FAMILY),
    line('SANGITHA \u2018GRACIOUS\u2019', 'I am stronger at carrying smiles. Raj is still learning.', FAMILY),
    line('SURAJ', 'Then you are both unbeaten. Come—the evening is cool, and your mother has made dinner.', SURAJ),
    line('SHLOK PARMAR', 'You once crossed the world looking for an ending, Suraj. Was this it?', SHLOK),
    line('SURAJ', 'No. This is the first day I stopped needing one.', SURAJ),
    line('NARRATOR', 'Suraj, Shlok Parmar, Raj and Sangitha—called Gracious—lived their lives peacefully on Gangaland. Suraj had no enemies there. Only a family, a field, and time.', GOLD),
  ];
}

export const STORY_SUMMARY =
  'From the ashes of Tabhi Pada to the green shores of Gangaland: Suraj\u2019s ten-year war ends where his life finally begins.';
