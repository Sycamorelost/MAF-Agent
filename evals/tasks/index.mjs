import { bugfixTasks } from './bugfix.mjs';
import { featureTasks } from './feature.mjs';
import { testTasks } from './test.mjs';
import { uiRenderTasks } from './ui-render.mjs';
import { uiInteractionTasks } from './ui-interaction.mjs';
import { debugStateTasks } from './debug-state.mjs';
import { debugDataTasks } from './debug-data.mjs';
import { multifileTasks } from './multifile.mjs';
import { processTasks } from './process.mjs';
import { modelingLpTasks } from './modeling-lp.mjs';
import { modelingStatsTasks } from './modeling-stats.mjs';
import { modelingNumericTasks } from './modeling-numeric.mjs';
import { modelingMultiTaskCTasks } from './modeling-multi-task-c.mjs';
import { modelingMultiTaskATasks } from './modeling-multi-task-a.mjs';
import { modelingSummarySheetTasks } from './modeling-summary-sheet.mjs';
import { writingTasks } from './writing.mjs';
import { scienceTasks } from './science.mjs';

export const tasks = [
  ...bugfixTasks,
  ...featureTasks,
  ...testTasks,
  ...uiRenderTasks,
  ...uiInteractionTasks,
  ...debugStateTasks,
  ...debugDataTasks,
  ...multifileTasks,
  ...processTasks,
  ...modelingLpTasks,
  ...modelingStatsTasks,
  ...modelingNumericTasks,
  ...modelingMultiTaskCTasks,
  ...modelingMultiTaskATasks,
  ...modelingSummarySheetTasks,
  ...writingTasks,
  ...scienceTasks,
];
