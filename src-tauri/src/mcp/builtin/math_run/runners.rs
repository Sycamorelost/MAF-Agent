//! 解释器侧运行器源码：统一固定种子、暴露产物目录，Python 额外拦截网络。

pub(super) const PY_RUNNER: &str = r#"# math_run 生成的运行器：固定种子、禁用网络，再执行目标脚本。
import json
import os
import random
import runpy
import socket
import sys

with open(sys.argv[1], encoding="utf-8") as f:
    cfg = json.load(f)

seed = int(cfg["seed"])
random.seed(seed)
try:
    import numpy as np

    np.random.seed(seed % (2 ** 32))
except Exception:
    pass
try:
    import matplotlib

    matplotlib.use("Agg")
except Exception:
    pass


def _blocked(*_args, **_kwargs):
    raise OSError("math_run 已禁用网络访问")


socket.socket = _blocked
socket.create_connection = _blocked

os.environ["MATH_RUN_OUT_DIR"] = cfg["out_dir"]
os.environ["MATH_RUN_INPUTS"] = os.pathsep.join(cfg.get("inputs", []))
sys.argv = [cfg["script"]] + list(cfg.get("args", []))
runpy.run_path(cfg["script"], run_name="__main__")
"#;

pub(super) const R_RUNNER: &str = r#"# math_run 生成的运行器：固定随机种子后执行目标脚本。
args <- commandArgs(trailingOnly = TRUE)
if (!requireNamespace("jsonlite", quietly = TRUE)) {
  stop("缺少 R 包 jsonlite：请先安装（install.packages(\"jsonlite\")），math_run 不自动安装依赖")
}
cfg <- jsonlite::fromJSON(args[[1]])
set.seed(as.integer(cfg$seed))
Sys.setenv(MATH_RUN_OUT_DIR = cfg$out_dir)
Sys.setenv(MATH_RUN_INPUTS = paste(cfg$inputs, collapse = .Platform$path.sep))
options(warn = 1)
sys.source(cfg$script, envir = globalenv())
"#;
