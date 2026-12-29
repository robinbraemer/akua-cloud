// Uses the service from ../database like any other binding. POST adds an order, GET lists them.
export default {
  async fetch(request, env) {
    const db = (sql, ...values) => env.DB.query("orders", sql, ...values);
    await db("CREATE TABLE IF NOT EXISTS orders (id INTEGER PRIMARY KEY, item TEXT)");
    if (request.method === "POST") await db("INSERT INTO orders (item) VALUES (?)", await request.text());
    return Response.json(await db("SELECT * FROM orders"));
  },
};
