import { render } from "preact";
import "./m0.css";

const params = new URLSearchParams(location.search);
render(<div class="card">Instance : {params.get("instance") ?? "?"}</div>, document.getElementById("root")!);
