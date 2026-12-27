const add = document.getElementById('add');
const items = document.getElementById('items');
const status = document.getElementById('status');
add.addEventListener('click', function () {
  const item = document.createElement('li');
  item.className = 'done';
  item.textContent = 'item';
  items.appendChild(item);
  status.textContent = 'added';
});
