export XDG_CONFIG_HOME="$HOME/.config"
export XDG_DATA_HOME="$HOME/.local/share"
export XDG_CACHE_HOME="$HOME/.cache"
export XDG_STATE_HOME="$HOME/.local/state"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/go/bin:$PATH"
export LESS="-R"
export LESS_TERMCAP_mb=$'\e[1;31m'
export LESS_TERMCAP_md=$'\e[1;36m'
export LESS_TERMCAP_me=$'\e[0m'
export LESS_TERMCAP_so=$'\e[1;44;33m'
export LESS_TERMCAP_se=$'\e[0m'
export LESS_TERMCAP_us=$'\e[1;32m'
export LESS_TERMCAP_ue=$'\e[0m'

HISTFILE="$XDG_STATE_HOME/bash/history"
HISTSIZE=50000
HISTFILESIZE=50000
HISTCONTROL=ignoreboth:erasedups
HISTIGNORE="ls:ll:la:cd:pwd:exit:clear:history"
HISTTIMEFORMAT="%F %T "

shopt -s histappend
shopt -s cmdhist
shopt -s lithist
shopt -s checkwinsize
shopt -s globstar
shopt -s nocaseglob
shopt -s dirspell
shopt -s autocd 2>/dev/null

PROMPT_COMMAND="history -a; history -n; ${PROMPT_COMMAND}"

parse_git_branch() {
  git branch 2>/dev/null | sed -n '/^\*/s/^\* //p'
}

# Use the terminal's ANSI palette instead of fixed truecolor values.
RED='\[\033[31m\]'
GREEN='\[\033[32m\]'
YELLOW='\[\033[33m\]'
BLUE='\[\033[34m\]'
MAUVE='\[\033[35m\]'
RESET='\[\033[0m\]'

PS1="${GREEN}\u${RESET}@${BLUE}\h${RESET} ${YELLOW}\w${RESET} \$(parse_git_branch && echo \"(${MAUVE}\$(parse_git_branch)${RESET})\")\n${BLUE}>${RESET} "

# Read a color from the terminal config; $2 is the fallback.
_theme_color() {
  local file="${XDG_CONFIG_HOME:-$HOME/.config}/foot/foot.ini" value
  value=$(awk -F= -v key="$1" '
    /^[[:space:]]*\[/ { colors = ($0 ~ /^[[:space:]]*\[colors/); next }
    colors {
      k = $1
      gsub(/[[:space:]]/, "", k)
      if (k == key) {
        v = $2
        sub(/^[[:space:]]+/, "", v)
        sub(/[[:space:]].*$/, "", v)
        sub(/^#/, "", v)
        print v
        exit
      }
    }' "$file" 2>/dev/null)
  printf '%s' "${value:-$2}"
}

export FZF_DEFAULT_OPTS="
  --height=60%
  --layout=reverse
  --border=none
  --no-separator
  --no-scrollbar
  --prompt='  '
  --pointer='  '
  --marker='  '
  --preview='_fzf_preview {}'
  --preview-window=right,65%,wrap,border-none
  --color=bg:#$(_theme_color background 1f1f1f),bg+:#$(_theme_color regular4 89b4fa),spinner:#$(_theme_color regular4 89b4fa),hl:#$(_theme_color regular6 94e2d5)
  --color=fg:#$(_theme_color foreground d6d6d6),header:#$(_theme_color regular4 89b4fa),info:#$(_theme_color regular2 a6e3a1),pointer:#$(_theme_color regular5 f5c2e7)
  --color=marker:#$(_theme_color regular5 f5c2e7),fg+:#$(_theme_color background 1f1f1f),prompt:#$(_theme_color regular4 89b4fa),hl+:#$(_theme_color regular3 f9e2af),gutter:#$(_theme_color background 1f1f1f)
"

alias xi='sudo xbps-install -S'
alias xr='sudo xbps-remove -R'
alias xq='xbps-query -Rs'
alias xu='sudo xbps-install -Su'
alias xc='sudo xbps-remove -Oo'
alias xl='xbps-query -l'

export BAT_THEME=ansi
alias ls='eza --group-directories-first'
alias ll='eza -l --group-directories-first --git --header'
alias la='eza -la --group-directories-first --git --header'
alias lt='eza --tree --level=2 --group-directories-first'
alias cat='bat --paging=never'
alias du='dust'
alias df='duf'

if [ -f /usr/share/bash-completion/bash_completion ]; then
  . /usr/share/bash-completion/bash_completion
fi

[ -f ~/.bashrc.local ] && source ~/.bashrc.local
