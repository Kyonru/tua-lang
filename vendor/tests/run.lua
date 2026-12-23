-- Plain-Lua tests for bundled runtimes. Run with `make runtime-test`
-- (any Lua 5.1+ interpreter; tests stub the LOVE APIs they need).
local runtime, tests = arg[1] or "vendor/runtime", arg[2] or "vendor/tests"
package.path = runtime .. "/?.lua;" .. tests .. "/?.lua;" .. package.path

local failures = 0
for _, name in ipairs({
  "vector_test",
  "sprite_test",
  "tween_test",
  "layout_test",
  "layout_cache_test",
  "layout_measure_test",
  "layout_grid_test",
  "layout_pose_test",
  "layout_input_test",
  "layout_inspect_test",
  "motion_test",
  "camera_test",
  "hotreload_test",
  "baton_test",
  "audio_design_test",
  "i18n_test",
  "save_test",
  "dialogue_test",
  "save_migrations_test",
  "log_test",
  "log_event_test",
  "log_file_test",
  "log_rotation_test",
  "log_screen_test",
}) do
  local ok, err = pcall(require, name)
  if ok then
    print("ok   " .. name)
  else
    failures = failures + 1
    print("FAIL " .. name .. ": " .. tostring(err))
  end
end
if failures > 0 then
  os.exit(1)
end
