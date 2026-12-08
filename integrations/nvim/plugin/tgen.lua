vim.api.nvim_create_user_command("TgenStatus", function()
  require("tgen").status()
end, { desc = "T-Generation: статус" })

vim.api.nvim_create_user_command("TgenDeadlines", function()
  require("tgen").deadlines()
end, { desc = "T-Generation: дедлайны" })

vim.api.nvim_create_user_command("TgenTasks", function()
  require("tgen").tasks()
end, { desc = "T-Generation: задачи" })

vim.api.nvim_create_user_command("TgenSubmit", function()
  require("tgen").submit()
end, { desc = "T-Generation: отправить буфер" })

vim.api.nvim_create_user_command("TgenWatch", function()
  require("tgen").watch()
end, { desc = "T-Generation: отправка при сохранении" })

vim.api.nvim_create_user_command("TgenUnwatch", function()
  require("tgen").unwatch()
end, { desc = "T-Generation: выключить watch" })
