" T-Generation Tracker for Vim
" Requires tgen in PATH or g:tgen_executable.

function! s:Exe() abort
  return get(g:, 'tgen_executable', 'tgen')
endfunction

function! s:Config() abort
  let l:cfg = {}
  let l:dir = getcwd()
  while l:dir !=# '/'
    let l:path = l:dir . '/.tgen.toml'
    if filereadable(l:path)
      for l:line in readfile(l:path)
        let l:line = substitute(l:line, '#.*$', '', '')
        let l:key = matchstr(l:line, '^\s*\zs[a-zA-Z0-9_-]\+\ze\s*=')
        let l:val = matchstr(l:line, '=\s*\zs.\{-}\ze\s*$')
        if !empty(l:key)
          let l:cfg[l:key] = substitute(l:val, '^["'']\|["'']$', '', 'g')
        endif
      endfor
      break
    endif
    let l:parent = fnamemodify(l:dir, ':h')
    if l:parent ==# l:dir | break | endif
    let l:dir = l:parent
  endwhile
  return l:cfg
endfunction

function! s:Status() abort
  let l:out = system(s:Exe() . ' status --json')
  if v:shell_error
    echohl ErrorMsg | echom l:out | echohl None
    return
  endif
  let l:data = json_decode(l:out)
  let l:student = get(l:data, 'student', {})
  echomsg 'T-Generation: ' . get(l:student, 'name', '—')
        \ . ' | место ' . get(l:student, 'place', '—')
        \ . ' | баллы ' . get(l:student, 'score', '—')
endfunction

function! s:Deadlines() abort
  let l:out = system(s:Exe() . ' deadlines --json')
  if v:shell_error
    echohl ErrorMsg | echom l:out | echohl None
    return
  endif
  let l:items = json_decode(l:out)
  let l:qf = []
  for l:item in l:items
    call add(l:qf, {
          \ 'filename': 'tgen://deadline/' . get(l:item, 'contest_id', ''),
          \ 'lnum': 1,
          \ 'col': 1,
          \ 'text': get(l:item, 'title', '') . '  ' . get(l:item, 'due_raw', ''),
          \ })
  endfor
  call setqflist(l:qf, 'r')
  copen
endfunction

function! s:Submit() abort
  let l:cfg = s:Config()
  let l:contest = get(l:cfg, 'contest', get(g:, 'tgen_contest', ''))
  let l:prob = get(l:cfg, 'prob_id', get(g:, 'tgen_prob_id', ''))
  let l:lang = get(l:cfg, 'lang', get(g:, 'tgen_lang', ''))
  if empty(l:contest) || empty(l:prob) || empty(l:lang)
    echohl ErrorMsg | echom 'tgen: нужен .tgen.toml (contest, prob_id, lang)' | echohl None
    return
  endif
  let l:input = join(getline(1, '$'), "\n")
  let l:cmd = s:Exe() . ' submit - --contest ' . shellescape(l:contest)
        \ . ' --prob-id ' . shellescape(l:prob)
        \ . ' --lang ' . shellescape(l:lang) . ' --yes'
  let l:out = system(l:cmd, l:input)
  if v:shell_error
    echohl ErrorMsg | echom l:out | echohl None
  else
    echomsg 'tgen: отправлено'
  endif
endfunction

command! TgenStatus call s:Status()
command! TgenDeadlines call s:Deadlines()
command! TgenSubmit call s:Submit()
