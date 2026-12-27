const result = document.getElementById('result');
const nameInput = document.getElementById('name');
const form = document.getElementById('form');
const submit = document.getElementById('submit');
const items = document.getElementById('items');
nameInput.addEventListener('focus', function () { result.textContent = 'focused'; });
nameInput.addEventListener('input', function () { result.textContent = nameInput.value; });
submit.addEventListener('click', function () { total = total + 4; });
form.addEventListener('submit', function (event) {
    event.preventDefault();
    result.textContent = 'submitted ' + nameInput.value;
    result.setAttribute('class', 'done');
    document.getElementById('old').remove();
    const item = document.createElement('span');
    item.setAttribute('id', 'new');
    item.textContent = 'added by handler';
    items.appendChild(item);
    fixtureAuthorize(function (ok) { if (ok) { result.setAttribute('data-task', 'done'); } });
});
