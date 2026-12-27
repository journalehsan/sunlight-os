(function () {
    var entry = document.getElementById("entry");
    var list = document.getElementById("tasks");
    var activeOnly = false;
    var tasks = [];

    function update() {
        for (var i = 0; i < tasks.length; i = i + 1) {
            var task = tasks[i];
            task.row.className = task.done ? (activeOnly ? "done hidden" : "done") : "";
        }
    }

    document.getElementById("new-task").addEventListener("submit", function (event) {
        event.preventDefault();
        var title = entry.value.trim();
        if (!title) return;
        var row = document.createElement("li");
        row.textContent = title;
        list.appendChild(row);
        tasks.push({ row: row, done: false });
        entry.value = "";
        update();
    });
    document.getElementById("complete").addEventListener("click", function () {
        if (tasks.length) {
            tasks[tasks.length - 1].done = true;
            update();
        }
    });
    document.getElementById("active").addEventListener("click", function () {
        activeOnly = true;
        update();
    });
    document.getElementById("all").addEventListener("click", function () {
        activeOnly = false;
        update();
    });
    document.getElementById("remove").addEventListener("click", function () {
        var kept = [];
        for (var i = 0; i < tasks.length; i = i + 1) {
            var task = tasks[i];
            if (task.done) task.row.remove();
            else kept.push(task);
        }
        tasks = kept;
    });
})();
