const form = document.getElementById('form');
const input = document.getElementById('entry');
const list = document.getElementById('tasks');
let task = null;
let completed = false;

form.addEventListener('submit', function (event) {
    event.preventDefault();
    if (task || !input.value) return;
    task = document.createElement('li');
    task.setAttribute('id', 'task');
    task.textContent = input.value;
    list.appendChild(task);
});
document.getElementById('toggle').addEventListener('click', function () {
    if (!task) return;
    completed = !completed;
    task.setAttribute('class', completed ? 'completed' : 'active');
});
document.getElementById('remove').addEventListener('click', function () {
    if (!task) return;
    task.remove();
    task = null;
    completed = false;
});
