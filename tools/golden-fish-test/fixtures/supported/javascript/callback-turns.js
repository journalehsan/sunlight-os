const root = document.getElementById("root");
const increment = document.getElementById("increment");
const value = document.getElementById("value");
let order = "";
let lastEvent;

(function () {
    var count = 0;
    function removed() {
        order = order + "removed";
    }
    function onClick(event) {
        if (event.target !== increment || event.currentTarget !== this || this !== increment) {
            throw "incorrect click receiver";
        }
        lastEvent = event;
        increment.removeEventListener("click", removed);
        count = count + 1;
        order = order + "L";
        value.textContent = "Count " + count;
        Promise.resolve(count).then(function (n) {
            order = order + "P";
            value.textContent = "Count " + n + " settled";
        }).then(function () {
            order = order + "Q";
        });
    }
    increment.addEventListener("click", onClick);
    increment.addEventListener("click", onClick);
    increment.addEventListener("click", removed);
})();

root.addEventListener("click", function (event) {
    if (event.target !== increment || event.currentTarget !== root) {
        throw "incorrect bubbled receiver";
    }
    order = order + "B";
});
increment.addEventListener("probe", function () {
    throw "listener failed";
});
increment.addEventListener("probe", function () {
    order = order + "S";
});
root.addEventListener("probe", function () {
    order = order + "T";
});
