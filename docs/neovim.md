# Neovim integration

`orgsync sync` runs after every write of a file under `~/org`, when Neovim starts and when it regains focus. Buffers reload through `checktime` (needs `autoread`, on by default in Neovim).

Exit codes: `0` ok, `1` error, `3` offline (changes stay queued), `4` another sync is running.

```lua
local org_root = vim.fn.expand("~/org")

local function orgsync(opts)
  opts = opts or {}
  vim.system({ "orgsync", "sync", "--quiet" }, { text = true }, function(result)
    vim.schedule(function()
      local message = vim.trim(result.stderr or "")
      if result.code == 4 then
        vim.defer_fn(function() orgsync(opts) end, 2000)
        return
      elseif result.code == 3 then
        if opts.verbose then
          vim.notify("orgsync: offline, changes queued", vim.log.levels.WARN)
        end
      elseif result.code ~= 0 then
        vim.notify(message, vim.log.levels.ERROR)
      elseif message ~= "" then
        vim.notify(message, vim.log.levels.WARN)
      elseif opts.verbose then
        vim.notify("orgsync: up to date")
      end
      vim.cmd("checktime")
    end)
  end)
end

local group = vim.api.nvim_create_augroup("orgsync", { clear = true })
vim.api.nvim_create_autocmd("BufWritePost", {
  group = group,
  pattern = org_root .. "/*.org",
  callback = function() orgsync() end,
})
vim.api.nvim_create_autocmd({ "VimEnter", "FocusGained" }, {
  group = group,
  callback = function() orgsync() end,
})
vim.api.nvim_create_user_command("OrgSync", function() orgsync({ verbose = true }) end, {})
```

With nvim-orgmode, point the agenda at the same root:

```lua
require("orgmode").setup({
  org_agenda_files = "~/org/**/*",
  org_default_notes_file = "~/org/refile.org",
})
```

## Clocking

Clocks live in the `:LOGBOOK:` drawer, the same format nvim-orgmode writes, so time clocked in Neovim, the web or the phone adds up in the weekly review.

| Action | Heading | Agenda |
| --- | --- | --- |
| Clock in | `<leader>oxi` | `I` |
| Clock out | `<leader>oxo` | `O` |
| Cancel the running clock | `<leader>oxq` | `X` |
| Jump to the running clock | `<leader>oxj` | |
| Clock report | | `R` |

Clocking edits the buffer without saving it: write (`:w`) so the autocmd syncs it. Only one clock runs at a time within a client; clocking in on the web or the phone stops a clock started there, not one still open in an unsynced buffer.

Show the running clock in the statusline:

```lua
vim.o.statusline = "%f %m%=%{v:lua.require('orgmode').statusline()} %l:%c"
```
