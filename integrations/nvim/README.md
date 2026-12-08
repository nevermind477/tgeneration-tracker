# tgen.nvim

Neovim-интеграция для T-Generation Tracker.

## Требования

- Neovim 0.10+
- `tgen` в `PATH` или `vim.g.tgen_executable`

## Установка

`lazy.nvim`:

```lua
{
  "nevermind477/tgeneration-tracker",
  config = function()
    vim.opt.runtimepath:append(vim.fn.getcwd() .. "/integrations/nvim")
    require("tgen")
  end,
}
```

Если плагин уже склонирован отдельно, добавь `integrations/nvim` в `runtimepath`.

## Команды

- `:TgenStatus` — плавающее окно с местом и баллами.
- `:TgenDeadlines` — дедлайны в quickfix.
- `:TgenTasks` — список задач.
- `:TgenSubmit` — отправить текущий буфер.
- `:TgenWatch` / `:TgenUnwatch` — отправка при сохранении.

## `.tgen.toml`

```toml
contest = "25010"
prob_id = "1"
lang = "1"
```

Ищется от текущего каталога вверх. Альтернатива — `vim.g.tgen_contest`,
`vim.g.tgen_prob_id`, `vim.g.tgen_lang`.

Отправка идёт через `tgen submit - --yes`; без конфигурации команда не
отправит ничего.
