<script>
  import { countdown, formatDate, openDeadline } from "./api.js";

  let { group, course } = $props();
  const urgent = $derived(
    group.due_at && new Date(group.due_at).getTime() - Date.now() < 86400000,
  );

  function activate() {
    openDeadline(group, course).catch(() => {});
  }
</script>

<div
  class="row-item click"
  role="button"
  tabindex="0"
  onclick={activate}
  onkeydown={(event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      activate();
    }
  }}
>
  <div class="left">
    <div class="title">{group.titles.join(" • ")}</div>
    <div class="sub">{formatDate(group.due_at || group.due_raw)} • {countdown(group.due_at)}</div>
  </div>
  <div class="right" class:urgent>{group.due_raw || ""}</div>
</div>
