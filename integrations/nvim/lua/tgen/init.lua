-- T-Generation Tracker integration for Neovim.
-- Requires the `tgen` CLI in PATH (or vim.g.tgen_executable).

local M = {}

local function exe()
  return vim.g.tgen_executable or "tgen"
end

local function notify(msg, level)
  vim.notify(msg, level or vim.log.levels.INFO, { title = "tgen" })
end

local function find_config()
  local start = vim.fn.getcwd()
  local dir = start
  while dir and dir ~= "/" do
    local path = dir .. "/.tgen.toml"
    if vim.fn.filereadable(path) == 1 then
      return path
    end
    local parent = vim.fn.fnamemodify(dir, ":h")
    if parent == dir then break end
    dir = parent
  end
  return nil
end

local function read_config()
  local path = find_config()
  local cfg = {}
  if not path then return cfg end
  for _, line in ipairs(vim.fn.readfile(path)) do
    line = line:gsub("#.*$", ""):gsub("%s+$", "")
    local key, value = line:match("^([%w_%-]+)%s*=%s*(.+)$")
    if key and value then
      cfg[key] = value:gsub("^['\"]", ""):gsub("['\"]$", "")
    end
  end
  cfg._path = path
  return cfg
end

local function run_json(args, callback)
  vim.system({ exe(), unpack(args) }, { text = true }, function(out)
    vim.schedule(function()
      if out.code ~= 0 then
        notify("tgen error: " .. (out.stderr or ""), vim.log.levels.ERROR)
        return
      end
      local ok, data = pcall(vim.json.decode, out.stdout or "{}")
      if not ok or type(data) ~= "table" then
        notify("tgen: некорректный JSON", vim.log.levels.ERROR)
        return
      end
      callback(data)
    end)
  end)
end

local function float(lines, title)
  local buf = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.api.nvim_buf_set_option(buf, "modifiable", false)
  local width = 0
  for _, line in ipairs(lines) do
    width = math.max(width, vim.fn.strdisplaywidth(line))
  end
  width = math.min(math.max(width + 2, 40), vim.o.columns - 6)
  local height = math.min(#lines, math.max(8, vim.o.lines - 6))
  local row = math.floor((vim.o.lines - height) / 2)
  local col = math.floor((vim.o.columns - width) / 2)
  local win = vim.api.nvim_open_win(buf, true, {
    relative = "editor",
    width = width,
    height = height,
    row = row,
    col = col,
    border = "rounded",
    title = title or "tgen",
  })
  vim.api.nvim_buf_set_keymap(buf, "n", "q", "<cmd>close<cr>", { silent = true })
  vim.api.nvim_buf_set_keymap(buf, "n", "<Esc>", "<cmd>close<cr>", { silent = true })
  return win, buf
end

function M.status()
  run_json({ "status", "--json" }, function(data)
    local personal = data.student or {}
    local lines = {
      "T-Generation Tracker",
      "course: " .. tostring(data.course or "—") .. " / " .. tostring(data.filter or "—"),
      "student: " .. tostring(personal.name or "—"),
      "place: " .. tostring(personal.place or "—")
        .. " / " .. tostring(personal.total_participants or "—"),
      "score: " .. tostring(personal.score or "—"),
      "participants: " .. tostring(data.total_participants or "—"),
    }
    float(lines, "tgen status")
  end)
end

function M.deadlines()
  run_json({ "deadlines", "--json" }, function(data)
    local qf = {}
    for _, item in ipairs(data) do
      table.insert(qf, {
        filename = "tgen://deadline/" .. tostring(item.contest_id),
        lnum = 1,
        col = 1,
        text = (item.title or "") .. "  " .. (item.due_raw or ""),
      })
    end
    vim.fn.setqflist(qf, "r")
    vim.cmd("copen")
  end)
end

function M.tasks()
  run_json({ "tasks", "--json" }, function(data)
    local lines = { "Задачи" }
    for _, contest in ipairs(data) do
      table.insert(lines, "")
      table.insert(lines, tostring(contest.contest_id) .. " • " .. tostring(contest.name))
      for _, problem in ipairs(contest.problems or {}) do
        table.insert(lines, "  " .. tostring(problem.short) .. ". " .. tostring(problem.long))
      end
    end
    float(lines, "tgen tasks")
  end)
end

function M.submit()
  local cfg = read_config()
  local contest = cfg.contest or vim.g.tgen_contest
  local prob = cfg.prob_id or cfg.task or vim.g.tgen_prob_id
  local lang = cfg.lang or vim.g.tgen_lang
  if not contest or not prob or not lang then
    notify(
      "Нужен .tgen.toml (contest, prob_id, lang) или vim.g.tgen_contest/tgen_prob_id/tgen_lang",
      vim.log.levels.ERROR
    )
    return
  end
  local lines = vim.api.nvim_buf_get_lines(0, 0, -1, false)
  local input = table.concat(lines, "\n")
  local cmd = {
    exe(), "submit", "-",
    "--contest", tostring(contest),
    "--prob-id", tostring(prob),
    "--lang", tostring(lang),
    "--yes",
  }
  vim.system(cmd, { stdin = input, text = true }, function(out)
    vim.schedule(function()
      if out.code == 0 then
        notify("tgen: отправлено\n" .. (out.stdout or ""))
      else
        notify("tgen submit: " .. (out.stderr or out.stdout or "error"), vim.log.levels.ERROR)
      end
    end)
  end)
end

function M.watch()
  local group = vim.api.nvim_create_augroup("TgenWatch", { clear = true })
  vim.api.nvim_create_autocmd("BufWritePost", {
    group = group,
    pattern = { "*.cpp", "*.cc", "*.c", "*.py", "*.rs", "*.java" },
    callback = function()
      M.submit()
    end,
  })
  notify("tgen watch: отправка при сохранении включена")
end

function M.unwatch()
  pcall(vim.api.nvim_del_augroup_by_name, "TgenWatch")
  notify("tgen watch выключен")
end

return M
