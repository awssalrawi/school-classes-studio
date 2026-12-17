import { createRoot } from "react-dom/client";
import books from "./books.svg";
import "./style.css";

function App() {
  return (
    <main>
      <img src={books} width="320" height="220" alt="" />
      <h1>School Classes Studio</h1>
      <p>The dashboard is under construction.</p>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
