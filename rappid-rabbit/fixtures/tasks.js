const form = document.getElementById("new-task");
const input = document.getElementById("task-title");
const list = document.getElementById("tasks");
const count = document.getElementById("remaining");
let remaining = 0;
let nextId = 0;

function updateCount(change) {
    remaining = remaining + change;
    count.textContent = remaining + " remaining";
}

form.addEventListener("submit", function(event) {
    event.preventDefault();
    const title = input.value.trim();
    if (!title) return;

    const row = document.createElement("li");
    const checkbox = document.createElement("input");
    checkbox.setAttribute("type", "checkbox");
    nextId = nextId + 1;
    const id = "task-" + nextId;
    checkbox.setAttribute("id", id);
    const label = document.createElement("label");
    label.setAttribute("for", id);
    label.textContent = title;
    const remove = document.createElement("button");
    remove.setAttribute("type", "button");
    remove.textContent = "Delete";

    function toggle() {
        updateCount(checkbox.checked ? -1 : 1);
    }
    function deleteTask() {
        const wasPending = !checkbox.checked;
        checkbox.removeEventListener("change", toggle);
        remove.removeEventListener("click", deleteTask);
        row.remove();
        if (wasPending) updateCount(-1);
    }

    checkbox.addEventListener("change", toggle);
    remove.addEventListener("click", deleteTask);
    row.appendChild(checkbox);
    row.appendChild(label);
    row.appendChild(remove);
    list.appendChild(row);
    updateCount(1);
    input.value = "";
    input.focus();
});
