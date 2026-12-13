#include "ben_common.hpp"

int main(int argc, char** argv) {
  ben::g_argc = argc;
  ben::g_argv = argv;
  ben::install_crash_handler();
  BEN_TRACE_FN("<main>", "src/main.ben", 1);
  BEN_TRACE_LINE(197);
  exit(run_turbine(ben::cli_args()));
  return 0;
}
