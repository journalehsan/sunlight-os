const load = document.getElementById("load");
const message = document.getElementById("status");
function render(releases) {
    for (let index = 0; index < 3; index = index + 1) {
        const row = document.getElementById("row" + index);
        row.textContent = releases[index] || "";
    }
}
load.addEventListener("click", function() {
    if (load.disabled) return;
    load.disabled = true;
    document.getElementById("rows").className = "hidden";
    message.textContent = "Loading releases...";
    fetch("/api/releases")
        .then(function(response) {
            if (!response.ok) throw "HTTP " + response.status;
            return response.json();
        })
        .then(function(releases) {
            render(releases);
            document.getElementById("rows").className = "";
            message.textContent = "Latest releases";
            load.disabled = false;
        })
        .catch(function(reason) {
            message.textContent = "Could not load releases: " + reason;
            load.disabled = false;
        });
});
